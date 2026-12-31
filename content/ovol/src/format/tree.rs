//! A record as a generic tree (for viewers: the OVol explorer). `#[derive(Codec)]` also derives [`Tree`], so every
//! record, and every record added later, shows field by field with its Rust type, with no per-kind viewer code.
//!
//! Read only and lossy on purpose: long runs of numbers (raw blocks) are summarized ([`Node::Numbers`] keeps a
//! preview and the count), so a viewer never copies a mesh to show it.

/// How many numbers of a run a [`Node::Numbers`] keeps.
pub const PREVIEW: usize = 256;

/// One value of a record.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// A number, a bool or a text, as text (numbers in full precision).
    Scalar(String),
    /// `Option::None`.
    Missing,
    /// A struct's fields, or a tuple struct's (named `0`, `1`, ...).
    Fields(Vec<Field>),
    /// An enum's variant and its fields (none for a unit variant).
    Variant(String, Vec<Field>),
    /// A list, an array or a tuple of values that are not plain numbers.
    List(Vec<Node>),
    /// A run of plain numbers (a list or array of `u8`..`f64`, or of fixed arrays of them): the element type, the
    /// count, and the first [`PREVIEW`] elements as text.
    Numbers {
        /// The element's Rust type (`u8`, `[f32; 3]`).
        ty: &'static str,
        /// Elements in all.
        len: usize,
        /// The first elements, as text.
        preview: Vec<String>,
    },
}

/// A named field.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// The field's name (its index for a tuple struct).
    pub name: String,
    /// Its Rust type, as written in the record (paths shortened: `Option<String>`, `Vec<Race>`).
    pub ty: String,
    /// Its value.
    pub node: Node,
}

/// A value that can show itself as a [`Node`].
pub trait Tree {
    /// The value as a node.
    fn tree(&self) -> Node;
    /// A slice of values as a node; plain numbers override this to give one [`Node::Numbers`].
    fn tree_slice(items: &[Self]) -> Node
    where
        Self: Sized,
    {
        Node::List(items.iter().map(Tree::tree).collect())
    }
    /// The element type's text when `Self` is a plain number or a fixed array of them, for [`Node::Numbers`].
    fn number_text(&self) -> Option<String> {
        None
    }
}

/// `std::any::type_name` with module paths removed (`alloc::vec::Vec<ovol::...::Race>` to `Vec<Race>`).
pub(crate) fn short_type(full: &str) -> String {
    let mut out = String::with_capacity(full.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        out.push_str(word.rsplit("::").next().unwrap_or(word));
        word.clear();
    };
    for c in full.chars() {
        if c.is_alphanumeric() || c == '_' || c == ':' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// A field (used by the derive).
pub fn field<T: Tree + ?Sized>(name: &str, ty: &str, v: &T) -> Field {
    Field {
        name: name.to_string(),
        ty: short_type(ty),
        node: v.tree(),
    }
}

fn numbers<T: Tree>(items: &[T]) -> Node {
    Node::Numbers {
        ty: std::any::type_name::<T>(),
        len: items.len(),
        preview: items.iter().take(PREVIEW).filter_map(Tree::number_text).collect(),
    }
}

macro_rules! scalar {
    ($($t:ty),*) => {$(
        impl Tree for $t {
            fn tree(&self) -> Node {
                Node::Scalar(self.to_string())
            }
            fn tree_slice(items: &[Self]) -> Node {
                numbers(items)
            }
            fn number_text(&self) -> Option<String> {
                Some(self.to_string())
            }
        }
    )*};
}
scalar!(u8, u16, u32, u64, i8, i16, i32, i64, f32, f64);

impl Tree for bool {
    fn tree(&self) -> Node {
        Node::Scalar(self.to_string())
    }
}

impl Tree for String {
    fn tree(&self) -> Node {
        Node::Scalar(format!("{self:?}"))
    }
}

impl Tree for str {
    fn tree(&self) -> Node {
        Node::Scalar(format!("{self:?}"))
    }
}

impl<T: Tree> Tree for Vec<T> {
    fn tree(&self) -> Node {
        T::tree_slice(self)
    }
}

impl<T: Tree> Tree for [T] {
    fn tree(&self) -> Node {
        T::tree_slice(self)
    }
}

impl<T: Tree> Tree for Box<T> {
    fn tree(&self) -> Node {
        (**self).tree()
    }
}

impl<T: Tree> Tree for Option<T> {
    fn tree(&self) -> Node {
        match self {
            Some(x) => x.tree(),
            None => Node::Missing,
        }
    }
}

impl<T: Tree, const N: usize> Tree for [T; N] {
    fn tree(&self) -> Node {
        T::tree_slice(self)
    }
    fn tree_slice(items: &[Self]) -> Node {
        // A run of fixed number arrays (vertices, colors) is one run; anything else a list.
        if items.first().is_some_and(|x| x.number_text().is_some()) {
            numbers(items)
        } else {
            Node::List(items.iter().map(Tree::tree).collect())
        }
    }
    fn number_text(&self) -> Option<String> {
        let parts: Option<Vec<String>> = self.iter().map(Tree::number_text).collect();
        parts.map(|p| format!("[{}]", p.join(", ")))
    }
}

macro_rules! tuple {
    ($($n:ident $i:tt),*) => {
        impl<$($n: Tree),*> Tree for ($($n,)*) {
            fn tree(&self) -> Node {
                Node::List(vec![$(self.$i.tree()),*])
            }
        }
    };
}
tuple!(A 0, B 1);
tuple!(A 0, B 1, C 2);

/// Whether a node holds nothing: `None`, an empty list or text, a run of no numbers.
pub fn is_empty(n: &Node) -> bool {
    match n {
        Node::Missing => true,
        Node::Scalar(s) => s == "\"\"",
        Node::List(v) => v.is_empty(),
        Node::Numbers { len, .. } => *len == 0,
        Node::Fields(_) | Node::Variant(..) => false,
    }
}

#[cfg(test)]
mod tests;
