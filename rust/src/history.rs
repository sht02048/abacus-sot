use crate::amount::Amount;
use crate::annotate::PRICE_FIXATED;
use crate::commodity::Commodity;
use crate::datetime::{self, DateTime};
use crate::pool;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct PricePoint {
    pub when: DateTime,
    pub price: Amount,
}

struct Edge {
    u: usize,
    v: usize,
    prices: BTreeMap<DateTime, Amount>,
}

/// Undirected price graph: one vertex per base commodity, one edge per commodity pair
/// holding every recorded price (keyed by time; a later price at the same time wins).
#[derive(Default)]
pub struct History {
    vertices: Vec<Commodity>,
    adj: Vec<Vec<usize>>,
    edges: Vec<Option<Edge>>,
}

/// An edge usable at `reftime`: its latest price at or before `reftime`, and its age.
#[derive(Clone)]
struct Usable {
    other: usize,
    weight: i64,
    point: PricePoint,
}

impl History {
    pub(crate) fn add_commodity(&mut self, c: &Commodity) {
        if c.graph_index().is_none() {
            c.set_graph_index(Some(self.vertices.len()));
            self.vertices.push(c.clone());
            self.adj.push(Vec::new());
        }
    }

    pub(crate) fn alias_commodity(&mut self, old: &Commodity, new: &Commodity) {
        if let Some(i) = old.graph_index().filter(|&i| i < self.vertices.len()) {
            self.vertices[i] = new.clone();
            new.set_graph_index(Some(i));
        }
    }

    fn find_edge(&self, a: usize, b: usize) -> Option<usize> {
        self.adj[a].iter().copied().find(|&e| {
            let ed = self.edges[e].as_ref().expect("live edge");
            (ed.u == a && ed.v == b) || (ed.u == b && ed.v == a)
        })
    }

    pub(crate) fn add_price(&mut self, source: &Commodity, target: &Commodity, when: DateTime, price: &Amount) {
        let (Some(sv), Some(tv)) = (source.graph_index(), target.graph_index()) else { return };
        if sv == tv {
            return;
        }
        let e = match self.find_edge(sv, tv) {
            Some(e) => e,
            None => {
                self.edges.push(Some(Edge { u: sv, v: tv, prices: BTreeMap::new() }));
                let e = self.edges.len() - 1;
                self.adj[sv].push(e);
                self.adj[tv].push(e);
                e
            }
        };
        self.edges[e].as_mut().unwrap().prices.insert(when, price.clone());
    }

    pub(crate) fn remove_price(&mut self, source: &Commodity, target: &Commodity, when: DateTime) {
        let (Some(sv), Some(tv)) = (source.graph_index(), target.graph_index()) else { return };
        let Some(e) = self.find_edge(sv, tv) else { return };
        let ed = self.edges[e].as_mut().unwrap();
        ed.prices.remove(&when);
        if ed.prices.is_empty() {
            self.edges[e] = None;
            self.adj[sv].retain(|&x| x != e);
            self.adj[tv].retain(|&x| x != e);
        }
    }

    fn usable_edges(&self, u: usize, reftime: DateTime, oldest: Option<DateTime>) -> Vec<Usable> {
        let mut out = Vec::new();
        for &e in &self.adj[u] {
            let ed = self.edges[e].as_ref().expect("live edge");
            let Some((&when, price)) = ed.prices.range(..=reftime).next_back() else { continue };
            if oldest.is_some_and(|o| when < o) {
                continue;
            }
            let other = if ed.u == u { ed.v } else { ed.u };
            out.push(Usable {
                other,
                weight: reftime.seconds_since(when),
                point: PricePoint { when, price: price.clone() },
            });
        }
        out
    }

    /// `print_map`: graphviz text of the non-built-in vertices and (with `moment`) the
    /// edges holding a price at or before it, both in creation order.
    pub(crate) fn graphviz(&self, moment: Option<DateTime>) -> String {
        let keep = |i: usize| !self.vertices[i].has_flags(crate::commodity::BUILTIN);
        let mut out = String::from("graph G {\n");
        for (i, c) in self.vertices.iter().enumerate() {
            if keep(i) {
                out.push_str(&format!("{}[label=\"{}\"];\n", i, c.base_symbol()));
            }
        }
        for ed in self.edges.iter().flatten() {
            if !keep(ed.u) || !keep(ed.v) {
                continue;
            }
            if moment.is_some_and(|m| ed.prices.range(..=m).next_back().is_none()) {
                continue;
            }
            out.push_str(&format!("{}--{} ;\n", ed.u, ed.v));
        }
        out.push_str("}\n");
        out
    }

    /// Every price on `source`'s edges within `[oldest, moment]`, as `(when, price)`.
    /// Prices recorded in terms of `source` are only reported (inverted) when
    /// `bidirectionally` is set.
    pub(crate) fn map_prices(
        &self,
        source: &Commodity,
        moment: DateTime,
        oldest: Option<DateTime>,
        bidirectionally: bool,
    ) -> Vec<(DateTime, Amount)> {
        let mut out = Vec::new();
        let Some(sv) = source.graph_index().filter(|&i| i < self.vertices.len()) else { return out };
        for u in self.usable_edges(sv, moment, oldest) {
            let e = self.find_edge(sv, u.other).unwrap();
            for (&when, price) in &self.edges[e].as_ref().unwrap().prices {
                if oldest.is_some_and(|o| when < o) || when > moment {
                    continue;
                }
                if price.commodity() == Some(source) {
                    if bidirectionally {
                        let mut p = price.inverted();
                        let to = if *source == self.vertices[sv] { u.other } else { sv };
                        p.set_commodity(Some(self.vertices[to].clone()));
                        out.push((when, p));
                    }
                } else {
                    out.push((when, price.clone()));
                }
            }
        }
        out
    }
}

/// Most recent price of `source` against any neighbour (the `-V` lookup).
fn find_price_any(source: &Commodity, moment: DateTime, oldest: Option<DateTime>) -> Option<PricePoint> {
    let (edges, sv_name, names) = pool::with_history(|h| {
        let sv = source.graph_index().filter(|&i| i < h.vertices.len())?;
        let edges = h.usable_edges(sv, moment, oldest);
        let names: Vec<Commodity> = edges.iter().map(|u| h.vertices[u.other].clone()).collect();
        Some((edges, h.vertices[sv].clone(), names))
    })?;
    let mut most_recent = moment;
    let mut price: Option<Amount> = None;
    for (u, other) in edges.iter().zip(names) {
        if price.is_none() || u.point.when > most_recent {
            most_recent = u.point.when;
            price = Some(u.point.price.clone());
        }
        let p = price.as_mut().unwrap();
        if p.commodity_or_null() == *source {
            p.invert();
            let to = if *source == sv_name { other } else { sv_name.clone() };
            p.set_commodity(Some(to));
        }
    }
    price.map(|price| PricePoint { when: most_recent, price })
}

struct DaryHeap {
    data: Vec<usize>,
    index: Vec<usize>,
}

const ARITY: usize = 4;
const NOT_IN_HEAP: usize = usize::MAX;

/// Four-ary indirect min-heap with the same sift order as the graph library the original
/// uses, so ties between equally fresh paths resolve the same way.
impl DaryHeap {
    fn new(n: usize) -> DaryHeap {
        DaryHeap { data: Vec::new(), index: vec![NOT_IN_HEAP; n] }
    }

    fn push(&mut self, v: usize, dist: &[i64]) {
        self.index[v] = self.data.len();
        self.data.push(v);
        self.sift_up(self.data.len() - 1, dist);
    }

    fn update(&mut self, v: usize, dist: &[i64]) {
        self.sift_up(self.index[v], dist);
    }

    fn sift_up(&mut self, mut idx: usize, dist: &[i64]) {
        if idx == 0 {
            return;
        }
        let moving = self.data[idx];
        let d = dist[moving];
        let orig = idx;
        let mut levels = 0;
        while idx != 0 {
            let parent = (idx - 1) / ARITY;
            if d < dist[self.data[parent]] {
                levels += 1;
                idx = parent;
            } else {
                break;
            }
        }
        idx = orig;
        for _ in 0..levels {
            let parent = (idx - 1) / ARITY;
            let pv = self.data[parent];
            self.index[pv] = idx;
            self.data[idx] = pv;
            idx = parent;
        }
        self.data[idx] = moving;
        self.index[moving] = idx;
    }

    fn pop(&mut self, dist: &[i64]) -> usize {
        let top = self.data[0];
        self.index[top] = NOT_IN_HEAP;
        let last = self.data.pop().unwrap();
        if self.data.is_empty() {
            return top;
        }
        self.data[0] = last;
        self.index[last] = 0;
        let mut idx = 0;
        let d = dist[last];
        let n = self.data.len();
        loop {
            let first = idx * ARITY + 1;
            if first >= n {
                break;
            }
            let count = (n - first).min(ARITY);
            let mut best = 0;
            let mut best_d = dist[self.data[first]];
            for i in 1..count {
                let id = dist[self.data[first + i]];
                if id < best_d {
                    best = i;
                    best_d = id;
                }
            }
            if best_d < d {
                let child = first + best;
                self.data.swap(child, idx);
                self.index[self.data[child]] = child;
                self.index[self.data[idx]] = idx;
                idx = child;
            } else {
                break;
            }
        }
        top
    }
}

/// Freshest conversion path from `source` to `target` (the `-X` lookup). A path's
/// distance is the age of its oldest price; prices are inverted when walked backwards.
fn find_price_to(
    source: &Commodity,
    target: &Commodity,
    moment: DateTime,
    oldest: Option<DateTime>,
) -> Option<PricePoint> {
    if source == target {
        return None;
    }
    let (n, sv, tv, graph, names) = pool::with_history(|h| {
        let n = h.vertices.len();
        let sv = source.graph_index().filter(|&i| i < n)?;
        let tv = target.graph_index().filter(|&i| i < n)?;
        let graph: Vec<Vec<Usable>> = (0..n).map(|u| h.usable_edges(u, moment, oldest)).collect();
        Some((n, sv, tv, graph, h.vertices.clone()))
    })?;

    let mut dist = vec![i64::MAX; n];
    let mut pred: Vec<usize> = (0..n).collect();
    let mut color = vec![0u8; n];
    dist[sv] = 0;
    let mut heap = DaryHeap::new(n);
    color[sv] = 1;
    heap.push(sv, &dist);
    while !heap.data.is_empty() {
        let u = heap.pop(&dist);
        for e in &graph[u] {
            let v = e.other;
            let nd = dist[u].max(e.weight);
            if color[v] == 0 {
                if nd < dist[v] {
                    dist[v] = nd;
                    pred[v] = u;
                }
                color[v] = 1;
                heap.push(v, &dist);
            } else if color[v] == 1 && nd < dist[v] {
                dist[v] = nd;
                pred[v] = u;
                heap.update(v, &dist);
            }
        }
        color[u] = 2;
    }

    let mut least_recent = moment;
    let mut price: Option<Amount> = None;
    let mut last_target = names[tv].clone();
    let mut v = tv;
    let mut u = pred[v];
    while u != v {
        let point = graph[u].iter().find(|e| e.other == v).map(|e| e.point.clone());
        if let Some(point) = point {
            let u_comm = &names[u];
            let v_comm = &names[v];
            if *u_comm != last_target && *v_comm != last_target {
                return None;
            }
            let first_run = price.is_none();
            if first_run || point.when < least_recent {
                least_recent = point.when;
            }
            let pprice = point.price;
            let forward = pprice.commodity_or_null() == last_target;
            let step = if forward { pprice } else { pprice.inverted() };
            match &mut price {
                Some(p) => p.multiply(&step, false),
                None => price = Some(step),
            }
            last_target = if last_target == *v_comm { u_comm.clone() } else { v_comm.clone() };
        }
        v = u;
        u = pred[v];
    }
    let mut price = price?;
    price.set_commodity(Some(target.clone()));
    Some(PricePoint { when: least_recent, price })
}

fn from_expr(expr: &str, comm: &Commodity, target: Option<&Commodity>, when: DateTime) -> Option<PricePoint> {
    let hook = pool::value_expr_hook()?;
    let price = hook(expr, comm, when, target)?;
    Some(PricePoint { when, price })
}

impl Commodity {
    /// Price of this commodity at `moment` (default: `--now`) in terms of `target`
    /// (default: the `D` commodity, else any neighbour). Lot-annotated commodities return
    /// a fixated price directly and otherwise default the target to the lot price's commodity.
    pub fn find_price(
        &self,
        target: Option<&Commodity>,
        moment: Option<DateTime>,
        oldest: Option<DateTime>,
    ) -> Option<PricePoint> {
        let when = moment.unwrap_or_else(datetime::current_time);
        let requested = target;
        let mut target = target.cloned();
        if let Some(d) = self.annotation() {
            if let Some(p) = &d.price {
                if d.has_flags(PRICE_FIXATED) {
                    return Some(PricePoint { when, price: p.clone() });
                } else if target.is_none() {
                    target = Some(p.commodity_or_null());
                }
            }
            if let Some(e) = &d.value_expr {
                return from_expr(e, self, requested, when);
            }
        }
        let passed = target.clone();
        let target = target.or_else(pool::default_commodity);
        if target.as_ref() == Some(self) {
            return None;
        }
        if let Some(e) = self.referent().value_expr() {
            return from_expr(&e, self, passed.as_ref(), when);
        }
        let referent = self.referent();
        match &target {
            Some(t) => find_price_to(&referent, t, when, oldest),
            None => find_price_any(&referent, when, oldest),
        }
    }

    pub fn map_prices(
        &self,
        moment: Option<DateTime>,
        oldest: Option<DateTime>,
        bidirectionally: bool,
    ) -> Vec<(DateTime, Amount)> {
        let when = moment.unwrap_or_else(datetime::current_time);
        let source = self.referent();
        pool::with_history(|h| h.map_prices(&source, when, oldest, bidirectionally))
    }
}
