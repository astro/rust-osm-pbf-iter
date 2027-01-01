use protobuf_iter::*;
use std::hash::{Hash, Hasher};

use super::info::Info;
use super::primitive_block::PrimitiveBlock;
use super::tags::TagsIter;

#[derive(Debug, Clone)]
pub struct Node<'a> {
    pub id: u64,
    pub lat: f64,
    pub lon: f64,
    pub info: Option<Info<'a>>,
    pub(super) tags_iter: TagsIter<'a>,
}

impl<'a> Node<'a> {
    pub fn parse(primitive_block: &'a PrimitiveBlock<'a>, data: &'a [u8]) -> Self {
        let mut id = 0;
        let mut lat = 0.0;
        let mut lon = 0.0;
        let mut info = None;
        let mut tags_iter = TagsIter::new(&primitive_block.stringtable);

        let iter = MessageIter::new(data);
        for m in iter.clone() {
            match m.tag {
                1 => id = Into::<i64>::into(m.value) as u64,
                2 => tags_iter.set_keys(*m.value),
                3 => tags_iter.set_values(*m.value),
                4 => {
                    info = Some(Info::parse(
                        &primitive_block.stringtable,
                        primitive_block.date_granularity,
                        *m.value,
                    ))
                }
                8 => lat = primitive_block.convert_lat(Into::<i64>::into(m.value)),
                9 => lon = primitive_block.convert_lon(Into::<i64>::into(m.value)),
                _ => (),
            }
        }

        Node {
            id,
            lat,
            lon,
            info,
            tags_iter,
        }
    }

    /// Iterate over this node's tags without allocating a vector.
    /// Each call starts at the first tag, just like on ways and relations.
    /// Use `node.tags().collect::<Vec<_>>()` if you need the previous vector representation.
    ///
    /// ```
    /// use osm_pbf_iter::{Primitive, tags::TagsIter};
    ///
    /// fn tags<'a>(primitive: &Primitive<'a>) -> TagsIter<'a> {
    ///     match primitive {
    ///         Primitive::Node(node) => node.tags(),
    ///         Primitive::Way(way) => way.tags(),
    ///         Primitive::Relation(relation) => relation.tags(),
    ///     }
    /// }
    /// ```
    pub fn tags(&self) -> TagsIter<'a> {
        self.tags_iter.clone()
    }
}

impl<'a> Hash for Node<'a> {
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        self.id.hash(state)
    }
}

impl<'a> Eq for Node<'a> {}

impl<'a> PartialEq for Node<'a> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_tags_are_repeatable() {
        let mut block = PrimitiveBlock::parse(&[]);
        block.stringtable = vec!["", "name", "A", "lit", "yes"];
        let node = Node::parse(&block, &[18, 2, 1, 3, 26, 2, 2, 4]);
        let mut first = node.tags();
        assert_eq!(first.next(), Some(("name", "A")));
        assert!(node.tags().eq([("name", "A"), ("lit", "yes")]));
        assert_eq!(first.next(), Some(("lit", "yes")));
        assert_eq!(first.next(), None);
    }
}
