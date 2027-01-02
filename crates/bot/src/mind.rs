//! The network, as it plays: `python/mtg_bot/net.py` has the same for learning, and a test compares the two.
//!
//! A card is its definition plus what was learned about that card. An object is its card and what holds for it now, and
//! hears from those that it blocks, carries, or aims at.
//! The state is the sum and the maximum of the objects in each place, and the numbers about the game. An option is
//! scored by what kind it is, the objects it is about, and the state.

use crate::{
    cards::{ABILITIES, Book, FEATURES, KIND},
    input::{
        BONDS, Choosable, FACTUAL_GLOBALS, GLOBALS, GROUPS, Input, MEMORY_GLOBALS, OBJECT, OPTION,
        SIMPLE_GLOBALS, SIMPLE_OPTION,
    },
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

/// `y += x * w` for each row of a matrix. Most inputs are zero, and those cost nothing.
struct Layer {
    outputs: usize,
    weights: Vec<f32>,
    bias: Vec<f32>,
}
impl Layer {
    fn add(&self, from: usize, x: impl IntoIterator<Item = f32>, to: &mut [f32]) {
        let rows = self.weights[from * self.outputs..].chunks_exact(self.outputs);
        for (x, row) in x.into_iter().zip(rows) {
            if x != 0.0 {
                for (y, w) in to.iter_mut().zip(row) {
                    *y = w.mul_add(x, *y);
                }
            }
        }
    }
    fn of(&self, x: &[f32]) -> Vec<f32> {
        let mut y = self.bias.clone();
        self.add(0, x.iter().copied(), &mut y);
        y
    }
}
fn relu(v: &mut [f32]) {
    v.iter_mut().for_each(|x| *x = x.max(0.0));
}

/// How definitions are read, node by node (`cards::Node`).
struct Reader {
    /// By the word, the one above it, and the one above that.
    words: [Layer; 3],
    place: Layer,
    number: Layer,
    mix: Layer,
    plain: Layer,
}
impl Reader {
    fn read(&self, row: &crate::cards::Row) -> [Vec<f32>; 2] {
        let mut y = self.plain.of(&row.features[..crate::cards::PLAIN]);
        let mut abilities = vec![0.0; ABILITIES * y.len()];
        let mut worked_out: HashMap<[i32; KIND], Vec<f32>> = HashMap::new();
        for node in row.nodes.iter() {
            let x = worked_out.entry(node.kind).or_insert_with(|| {
                let [word, up, upper, place, above, ten] = node.kind;
                let n = ten as f32 / 10.0;
                let is = |b: bool| f32::from(b);
                let n =
                    [n / 4.0, is(n == 0.0), is(n == 1.0), is(n == 2.0), is(n < 0.0), is(n > 4.0)];
                let mut x = self.number.of(&n);
                for (layer, w) in self.words.iter().zip([word, up, upper]) {
                    layer.add(w as usize, [1.0], &mut x);
                }
                self.place.add(place as usize, [1.0], &mut x);
                self.place.add(above as usize, [1.0], &mut x);
                relu(&mut x);
                let mut x = self.mix.of(&x);
                relu(&mut x);
                x
            });
            let at = usize::from(node.ability) * y.len();
            for ((a, y), x) in abilities[at..].iter_mut().zip(&mut y).zip(x) {
                *a += *x / 4.0;
                *y += *x / 4.0;
            }
        }
        [y, abilities]
    }
}

/// Two objects that have to do with each other tell each other what they are (`Input::links`).
struct Bonds {
    /// For each kind of bond, first for the one that does something, and then for the other one.
    told: Layer,
    players: Layer,
}

/// The two objects of an option are compared with each other.
struct Pair {
    sides: [Layer; 2],
    deeper: Layer,
}

/// Each option looks at all objects.
struct Look {
    ask: Layer,
    keys: Layer,
    values: Layer,
    told: Layer,
}
const HEADS: usize = 4;

/// A network. Each part that is an `Option` is there if the file has it, so that older networks still play.
pub struct Net {
    /// The names of the cards that it knows, in the order of their identities.
    pub cards: Vec<String>,
    /// The words of definitions that it knows.
    pub words: Vec<String>,
    /// Whatever the one who made it wrote down.
    pub about: Value,
    /// The first networks added up the words of a card in 256 places, whatever was in the same place.
    hashed: Option<Layer>,
    reader: Option<Reader>,
    identity: Layer,
    object: [Layer; 2],
    bonds: Option<Bonds>,
    even: Option<[Vec<f32>; 2]>,
    state: [Layer; 2],
    value: [Layer; 2],
    query: Layer,
    option: Layer,
    taken: Layer,
    pair: Option<Pair>,
    which: Option<Layer>,
    look: Option<Look>,
    score: Layer,
    /// How many of the numbers about the game and about an option it sees: all, or those before `think.rs`.
    sees: [usize; 2],
}

/// What it says about a decision.
#[derive(Clone, PartialEq, Debug)]
pub struct Verdict {
    /// How likely each option is to be chosen.
    pub chances: Vec<f32>,
    /// How likely the player is to win.
    pub value: f32,
}

impl Net {
    /// Whether it sees what the opponent did (`memory.rs`), which games then have to write down.
    pub fn remembers(&self) -> bool {
        self.sees[0] == MEMORY_GLOBALS
    }
    /// Whether it cheats, and sees what the opponent holds.
    pub fn peeks(&self) -> bool {
        self.sees[0] == GLOBALS
    }
    /// A line of JSON that says what follows, and then all numbers one after the other.
    pub fn read(bytes: &[u8]) -> Result<Net, String> {
        let end = bytes.iter().position(|b| *b == b'\n').ok_or("there is no first line")?;
        let head: Value = serde_json::from_slice(&bytes[..end]).map_err(|e| e.to_string())?;
        let mut numbers =
            bytes[end + 1..].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b));
        let mut found = HashMap::new();
        // A network plays without what it only needs for learning.
        let needless = |name: &str| name.starts_with("guess.");
        for t in head["tensors"].as_array().ok_or("no tensors")? {
            let name = t[0].as_str().ok_or("a tensor without a name")?;
            let shape = t[1].as_array().ok_or("a tensor without a shape")?;
            let shape: Vec<_> = shape.iter().map(|n| n.as_u64().unwrap_or(0) as usize).collect();
            let all: Vec<f32> = numbers.by_ref().take(shape.iter().product()).collect();
            if all.len() != shape.iter().product::<usize>() {
                return Err(format!("{name} is cut off"));
            }
            if !all.iter().all(|x| x.is_finite()) {
                return Err(format!("{name} has numbers that aren't any"));
            }
            if !needless(name) {
                found.insert(name.to_string(), (shape, all));
            }
        }
        if numbers.next().is_some() {
            return Err("there is more than the first line says".into());
        }
        let has = |name: &str| found.contains_key(name);
        let [hashed, reader, bonds, even, pair, which, look] = [
            "card.weight",
            "word.weight",
            "bonds.weight",
            "even.weight",
            "side1.weight",
            "which.weight",
            "ask.weight",
        ]
        .map(has);
        let list = |name: &str| -> Vec<String> {
            let all = head[name].as_array().into_iter().flatten();
            all.filter_map(|c| c.as_str().map(str::to_string)).collect()
        };
        if head["cards"].as_array().is_none() {
            return Err("no cards".into());
        }
        let (cards, words) = (list("cards"), list("words"));
        let even = if even {
            let mut get = |n: &str| found.remove(n).map(|t| t.1).ok_or(format!("{n} is missing"));
            Some([get("even.weight")?, get("even.bias")?])
        } else {
            None
        };
        // How many go in and come out, and whether something is added at the end.
        let mut layer = |name: &str, inputs: usize, outputs: usize, bias: bool| {
            let mut get = |name: String| found.remove(&name).ok_or(format!("{name} is missing"));
            let (shape, weights) = get(format!("{name}.weight"))?;
            let bias = if bias { get(format!("{name}.bias"))?.1 } else { vec![0.0; shape[1]] };
            // 0 stands for any number.
            let fits = |n: usize, wanted: usize| wanted == 0 || n == wanted;
            if shape.len() != 2
                || !fits(shape[0], inputs)
                || !fits(shape[1], outputs)
                || bias.len() != shape[1]
            {
                return Err(format!("{name}: {shape:?} instead of {inputs} and {outputs}"));
            }
            Ok(Layer { outputs: shape[1], weights, bias })
        };
        let identity = layer("identity", cards.len() + 1, 0, false)?;
        let c = identity.outputs;
        let hashed = if hashed { Some(layer("card", FEATURES, c, true)?) } else { None };
        let known = words.len() + 1;
        let reader = if reader {
            Some(Reader {
                words: [
                    layer("word", known, c, false)?,
                    layer("up", known, c, false)?,
                    layer("upper", known, c, false)?,
                ],
                place: layer("place", 8, c, false)?,
                number: layer("number", 6, c, true)?,
                mix: layer("mix", c, c, true)?,
                plain: layer("plain", crate::cards::PLAIN, c, true)?,
            })
        } else {
            None
        };
        if hashed.is_some() == reader.is_some() {
            return Err("one way of reading cards is needed".into());
        }
        let first = layer("object1", c + OBJECT, 0, true)?;
        let second = layer("object2", first.outputs, 0, true)?;
        let o = second.outputs;
        let bonds = if bonds {
            let told = layer("bonds", 2 * BONDS * o, o, false)?;
            Some(Bonds { told, players: layer("players", 2, o, false)? })
        } else {
            None
        };
        if even.as_ref().is_some_and(|e| e.iter().any(|x| x.len() != GROUPS * 2 * o)) {
            return Err("even: wrong shape".into());
        }
        let state1 = layer("state1", 0, 0, true)?;
        let inputs = state1.weights.len() / state1.outputs.max(1);
        let sees = [
            [GLOBALS, OPTION],
            [MEMORY_GLOBALS, OPTION],
            [FACTUAL_GLOBALS, OPTION],
            [SIMPLE_GLOBALS, SIMPLE_OPTION],
        ]
        .into_iter()
        .find(|s| s[0] + GROUPS * 2 * o == inputs)
        .ok_or(format!("state1: {inputs} inputs don't fit"))?;
        let state2 = layer("state2", state1.outputs, 0, true)?;
        let s = state2.outputs;
        let value1 = layer("value1", s, 0, true)?;
        let value2 = layer("value2", value1.outputs, 1, true)?;
        let query = layer("query", s, 0, true)?;
        let q = query.outputs;
        let pair = if pair {
            let sides = [layer("side1", o, q, false)?, layer("side2", o, q, false)?];
            Some(Pair { sides, deeper: layer("deeper", q, q, true)? })
        } else {
            None
        };
        let which = if which { Some(layer("which", c, q, false)?) } else { None };
        let look = if look {
            let ask = layer("ask", q, 0, true)?;
            let w = ask.outputs;
            let (keys, values) = (layer("keys", o, w, true)?, layer("values", o, w, true)?);
            Some(Look { ask, keys, values, told: layer("told", w, q, true)? })
        } else {
            None
        };
        let net = Net {
            option: layer("option", sees[1] + 2 * o, q, false)?,
            sees,
            taken: layer("taken", o, q, false)?,
            score: layer("score", q, 1, true)?,
            about: head["about"].clone(),
            object: [first, second],
            state: [state1, state2],
            value: [value1, value2],
            cards,
            words,
            hashed,
            reader,
            identity,
            bonds,
            even,
            query,
            pair,
            which,
            look,
        };
        match found.keys().next() {
            Some(name) => Err(format!("nothing uses {name}")),
            None => Ok(net),
        }
    }
}

/// What was worked out about an object.
struct Known {
    is: Vec<f32>,
    /// For `Look`; otherwise empty.
    keys: Vec<f32>,
    values: Vec<f32>,
}
impl Known {
    fn new(net: &Net, is: Vec<f32>) -> Rc<Known> {
        let of = |l: fn(&Look) -> &Layer| net.look.as_ref().map_or(vec![], |look| l(look).of(&is));
        Rc::new(Known { keys: of(|l| &l.keys), values: of(|l| &l.values), is })
    }
}

/// Uses a network for one game after the other, and remembers what it has worked out.
pub struct Mind<'a> {
    net: &'a Net,
    book: &'a Book,
    /// Each card, and each of its abilities.
    cards: HashMap<u32, [Vec<f32>; 2]>,
    objects: HashMap<(u32, [i8; OBJECT]), Rc<Known>>,
}

impl<'a> Mind<'a> {
    pub fn new(net: &'a Net, book: &'a Book) -> Self {
        Mind { net, book, cards: HashMap::new(), objects: HashMap::new() }
    }

    fn object(&mut self, card: u32, about: &[i8; OBJECT]) -> Rc<Known> {
        if self.objects.len() > 20_000 {
            self.objects.clear();
        }
        let (net, book, cards) = (self.net, self.book, &mut self.cards);
        let known = self.objects.entry((card, *about)).or_insert_with(|| {
            let [c, _] = cards.entry(card).or_insert_with(|| {
                let row = book.row(card);
                let [mut y, abilities] = match (&net.reader, &net.hashed) {
                    (Some(r), _) => r.read(&row),
                    (_, Some(h)) => [h.of(&row.features), vec![]],
                    _ => unreachable!("it was looked at in `read`"),
                };
                net.identity.add(row.identity as usize, [1.0], &mut y);
                relu(&mut y);
                [y, abilities]
            });
            let mut y = net.object[0].of(c);
            net.object[0].add(c.len(), about.iter().map(|n| f32::from(*n) / 4.0), &mut y);
            relu(&mut y);
            let mut y = net.object[1].of(&y);
            relu(&mut y);
            Known::new(net, y)
        });
        known.clone()
    }

    /// All objects, after they have heard from those that they have to do with.
    fn objects(&mut self, input: &Input) -> Vec<Rc<Known>> {
        let mut all: Vec<_> = input.objects.iter().map(|r| self.object(r.card, &r.about)).collect();
        let Some(bonds) = &self.net.bonds else { return all };
        let (n, o) = (all.len(), bonds.told.outputs);
        let mut heard: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
        for l in &input.links {
            let (from, to, bond) = (l.from as usize, l.to as usize, 2 * l.bond as usize);
            for (me, other, kind) in [(from, to, bond), (to, from, bond + 1)] {
                // Nobody asks what a player has heard.
                if me < n {
                    let y = heard.entry(me).or_insert_with(|| vec![0.0; o]);
                    let x = match all.get(other) {
                        Some(k) => &k.is[..],
                        None => &bonds.players.weights[(other - n) * o..][..o],
                    };
                    bonds.told.add(kind * o, x.iter().copied(), y);
                }
            }
        }
        for (i, mut y) in heard {
            relu(&mut y);
            y.iter_mut().zip(&all[i].is).for_each(|(y, x)| *y += x);
            all[i] = Known::new(self.net, y);
        }
        all
    }

    pub fn judge(&mut self, input: &Input) -> Verdict {
        let net = self.net;
        let o = net.object[1].outputs;
        let objects = self.objects(input);
        let mut pooled = vec![0.0f32; GROUPS * 2 * o];
        for (row, known) in input.objects.iter().zip(&objects) {
            let (count, at) = (f32::from(row.count) / 4.0, usize::from(row.group) * 2 * o);
            let (sum, most) = pooled[at..at + 2 * o].split_at_mut(o);
            for ((s, m), y) in sum.iter_mut().zip(most).zip(&known.is) {
                *s = y.mul_add(count, *s);
                *m = m.max(*y);
            }
        }
        if let Some([weight, bias]) = &net.even {
            let n = pooled.len() as f32;
            let mean = pooled.iter().sum::<f32>() / n;
            let spread = pooled.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n;
            let by = 1.0 / (spread + 1e-5).sqrt();
            for ((x, w), b) in pooled.iter_mut().zip(weight).zip(bias) {
                *x = (*x - mean) * by * w + b;
            }
        }
        let mut y = net.state[0].of(&input.globals[..net.sees[0]]);
        net.state[0].add(net.sees[0], pooled, &mut y);
        relu(&mut y);
        let mut state = net.state[1].of(&y);
        relu(&mut state);
        let mut y = net.value[0].of(&state);
        relu(&mut y);
        let value = 1.0 / (1.0 + (-net.value[1].of(&y)[0]).exp());

        let mut query = net.query.of(&state);
        for t in &input.taken {
            net.taken.add(0, objects[*t as usize].is.iter().copied(), &mut query);
        }
        let scores: Vec<f32> =
            input.options.iter().map(|x| self.score(x, input, &objects, &query)).collect();
        let most = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mut chances: Vec<f32> = scores.iter().map(|s| (s - most).exp()).collect();
        let all: f32 = chances.iter().sum();
        chances.iter_mut().for_each(|c| *c /= all);
        Verdict { chances, value }
    }

    fn score(&self, x: &Choosable, input: &Input, objects: &[Rc<Known>], query: &[f32]) -> f32 {
        let net = self.net;
        let o = net.object[1].outputs;
        let mut y = query.to_vec();
        let sees = net.sees[1];
        net.option.add(0, x.about[..sees].iter().map(|n| f32::from(*n) / 4.0), &mut y);
        let about = x.objects.map(|at| at.map(|at| &objects[at as usize].is));
        for (i, is) in about.iter().enumerate() {
            if let Some(is) = is {
                net.option.add(sees + i * o, is.iter().copied(), &mut y);
            }
        }
        if let (Some(pair), [Some(a), Some(b)]) = (&net.pair, about) {
            let (a, b) = (pair.sides[0].of(a), pair.sides[1].of(b));
            y.iter_mut().zip(a.iter().zip(b)).for_each(|(y, (a, b))| *y += a * b);
        }
        if let (Some(which), Some(nth), Some(from)) = (&net.which, x.ability(), x.objects[0]) {
            let abilities = &self.cards[&input.objects[from as usize].card][1];
            let c = net.identity.outputs;
            which.add(0, abilities[nth * c..][..c].iter().copied(), &mut y);
        }
        if let Some(look) = &net.look {
            let mut h = y.clone();
            relu(&mut h);
            let seen = seen(&look.ask.of(&h), objects);
            for (y, x) in y.iter_mut().zip(look.told.of(&seen)) {
                *y += x;
            }
        }
        relu(&mut y);
        if let Some(pair) = &net.pair {
            let mut more = pair.deeper.of(&y);
            relu(&mut more);
            y.iter_mut().zip(more).for_each(|(y, x)| *y += x);
        }
        net.score.bias[0] + y.iter().zip(&net.score.weights).map(|(y, w)| y * w).sum::<f32>()
    }
}

/// What the objects have to say to a question, each as much as it fits.
fn seen(ask: &[f32], objects: &[Rc<Known>]) -> Vec<f32> {
    let size = ask.len() / HEADS;
    let mut out = vec![0.0; ask.len()];
    for (head, ask) in ask.chunks_exact(size).enumerate() {
        let at = head * size..(head + 1) * size;
        let fit = |k: &Rc<Known>| {
            k.keys[at.clone()].iter().zip(ask).map(|(k, a)| k * a).sum::<f32>()
                / (size as f32).sqrt()
        };
        let fits: Vec<f32> = objects.iter().map(fit).collect();
        let most = fits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let all: f32 = fits.iter().map(|f| (f - most).exp()).sum();
        for (k, f) in objects.iter().zip(&fits) {
            let much = (f - most).exp() / all;
            for (y, v) in out[at.clone()].iter_mut().zip(&k.values[at.clone()]) {
                *y = v.mul_add(much, *y);
            }
        }
    }
    out
}
