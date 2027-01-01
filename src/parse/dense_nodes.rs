use crate::{
    Node, PrimitiveBlock, delta::DeltaEncodedIter, dense_info::DenseInfoParser, tags::TagsIter,
};
use protobuf_iter::*;

pub struct DenseNodesParser<'a> {
    primitive_block: &'a PrimitiveBlock<'a>,
    ids: DeltaEncodedIter<'a, PackedVarint, i64>,
    lats: DeltaEncodedIter<'a, PackedVarint, i64>,
    lons: DeltaEncodedIter<'a, PackedVarint, i64>,
    infos: Option<DenseInfoParser<'a>>,
    keys_vals: PackedIter<'a, PackedVarint, u32>,
}

impl<'a> DenseNodesParser<'a> {
    pub fn new(primitive_block: &'a PrimitiveBlock<'a>, data: &'a [u8]) -> Option<Self> {
        let iter = MessageIter::new(data);

        Some(DenseNodesParser {
            primitive_block,
            ids: DeltaEncodedIter::new(iter.clone().tag::<ParseValue<'a>>(1).nth(0)?),
            lats: DeltaEncodedIter::new(iter.clone().tag::<ParseValue<'a>>(8).nth(0)?),
            lons: DeltaEncodedIter::new(iter.clone().tag::<ParseValue<'a>>(9).nth(0)?),
            infos: iter
                .clone()
                .tag::<ParseValue<'a>>(5)
                .nth(0)
                .and_then(|value| DenseInfoParser::new(primitive_block, *value)),
            // The field may be omitted when all nodes are tagless.
            keys_vals: PackedIter::new(iter.tag::<&[u8]>(10).next().unwrap_or_default()),
        })
    }
}

impl<'a> Iterator for DenseNodesParser<'a> {
    type Item = Node<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let info = self.infos.as_mut().and_then(|infos| infos.next());

        Some(Node {
            id: self.ids.next()? as u64,
            lat: self.primitive_block.convert_lat(self.lats.next()?),
            lon: self.primitive_block.convert_lon(self.lons.next()?),
            info,
            tags_iter: TagsIter::dense(&self.primitive_block.stringtable, &mut self.keys_vals),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Three delta-coded IDs and coordinates, before the optional keys_vals field.
    const NODES: &[u8] = &[10, 3, 2, 2, 2, 66, 3, 0, 0, 0, 74, 3, 0, 0, 0];

    #[test]
    fn dense_tags_are_independent_of_node_iteration() {
        let mut block = PrimitiveBlock::parse(&[]);
        block.stringtable = vec![""; 130];
        block.stringtable[1..5].copy_from_slice(&["name", "A", "lit", "yes"]);
        block.stringtable[129] = "B";
        // Two tags, no tags, then one tag with a multi-byte value index.
        let data = [NODES, &[82, 10, 1, 2, 3, 4, 0, 0, 1, 129, 1, 0]].concat();
        let mut nodes = DenseNodesParser::new(&block, &data).unwrap();
        let first = nodes.next().unwrap();
        assert_eq!(nodes.next().unwrap().tags().next(), None);
        let last = nodes.next().unwrap();
        assert!(nodes.next().is_none());
        assert!(last.tags().eq([("name", "B")]));
        assert!(first.tags().eq([("name", "A"), ("lit", "yes")]));
        let mut tags = first.tags();
        assert_eq!(tags.nth(2), None);
        assert_eq!(tags.next(), None);
    }

    #[test]
    fn dense_nodes_without_tags() {
        let block = PrimitiveBlock::parse(&[]);
        for data in [NODES.to_vec(), [NODES, &[82, 0]].concat()] {
            let nodes = DenseNodesParser::new(&block, &data).unwrap();
            assert!(nodes.map(|node| node.tags().count()).eq([0, 0, 0]));
        }
    }
}
