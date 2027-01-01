use protobuf_iter::*;
use std::fmt;

type Indices<'a> = PackedIter<'a, PackedVarint, u32>;

#[derive(Clone)]
enum Values<'a> {
    Separate { indices: Indices<'a> },
    // Dense nodes store alternating keys and values in the same stream.
    Interleaved { pairs_left: usize },
}

#[derive(Clone)]
pub struct TagsIter<'a> {
    keys: Indices<'a>,
    values: Values<'a>,
    stringtable: &'a [&'a str],
}

impl<'a> TagsIter<'a> {
    pub fn new(stringtable: &'a [&'a str]) -> Self {
        TagsIter {
            keys: Indices::new(&[]),
            values: Values::Separate {
                indices: Indices::new(&[]),
            },
            stringtable,
        }
    }

    pub(super) fn dense(stringtable: &'a [&'a str], indices: &mut Indices<'a>) -> Self {
        // Keep an independent cursor for this node and advance the block's cursor
        // past the zero delimiter, even if the caller never reads the tags.
        let keys = indices.clone();
        let pairs_left = indices.by_ref().take_while(|&id| id != 0).count() / 2;
        Self {
            keys,
            values: Values::Interleaved { pairs_left },
            stringtable,
        }
    }

    pub fn set_keys(&mut self, buf: &'a [u8]) {
        self.keys = Indices::new(buf);
    }

    pub fn set_values(&mut self, buf: &'a [u8]) {
        self.values = Values::Separate {
            indices: Indices::new(buf),
        };
    }
}

impl<'a> Iterator for TagsIter<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        let (key, value) = match &mut self.values {
            Values::Separate { indices } => (self.keys.next()?, indices.next()?),
            Values::Interleaved { pairs_left } => {
                *pairs_left = pairs_left.checked_sub(1)?;
                (self.keys.next()?, self.keys.next()?)
            }
        };
        Some((
            *self.stringtable.get(key as usize)?,
            *self.stringtable.get(value as usize)?,
        ))
    }
}

impl<'a> fmt::Debug for TagsIter<'a> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{{")?;
        for (i, (key, val)) in self.clone().enumerate() {
            if i > 0 {
                write!(f, ",")?;
            }
            write!(f, " {}={:?}", key, val)?;
        }
        write!(f, " }}")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::TagsIter;

    const STRINGTABLE: [&str; 4] = ["highway", "yes", "crossing", "lit"];

    #[test]
    fn test_normal() {
        let mut iter = TagsIter::new(&STRINGTABLE);
        iter.set_keys(&[0, 3]);
        iter.set_values(&[2, 1]);
        assert_eq!(
            format!("{:?}", iter),
            "{ highway=\"crossing\", lit=\"yes\" }"
        );
        assert_eq!(iter.next(), Some(("highway", "crossing")));
        assert_eq!(iter.next(), Some(("lit", "yes")));
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_no_keys() {
        let mut iter = TagsIter::new(&STRINGTABLE);
        iter.set_values(&[2, 1]);
        assert_eq!(format!("{:?}", iter), "{ }");
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_no_values() {
        let mut iter = TagsIter::new(&STRINGTABLE);
        iter.set_keys(&[0, 3]);
        assert_eq!(format!("{:?}", iter), "{ }");
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_no_keys_no_values() {
        let mut iter = TagsIter::new(&STRINGTABLE);
        assert_eq!(format!("{:?}", iter), "{ }");
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_fewer_keys_than_values() {
        let mut iter = TagsIter::new(&STRINGTABLE);
        iter.set_keys(&[0]);
        iter.set_values(&[2, 1]);
        assert_eq!(format!("{:?}", iter), "{ highway=\"crossing\" }");
        assert_eq!(iter.next(), Some(("highway", "crossing")));
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_fewer_values_than_keys() {
        let mut iter = TagsIter::new(&STRINGTABLE);
        iter.set_keys(&[0, 3]);
        iter.set_values(&[2]);
        assert_eq!(format!("{:?}", iter), "{ highway=\"crossing\" }");
        assert_eq!(iter.next(), Some(("highway", "crossing")));
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_key_overflows_stringtable() {
        let mut iter = TagsIter::new(&STRINGTABLE);
        iter.set_keys(&[4, 3]);
        iter.set_values(&[2, 1]);
        assert_eq!(format!("{:?}", iter), "{ }");
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_value_overflows_stringtable() {
        let mut iter = TagsIter::new(&STRINGTABLE);
        iter.set_keys(&[0, 3]);
        iter.set_values(&[2, 210]);
        assert_eq!(format!("{:?}", iter), "{ highway=\"crossing\" }");
        assert_eq!(iter.next(), Some(("highway", "crossing")));
        assert_eq!(iter.next(), None);
    }
}
