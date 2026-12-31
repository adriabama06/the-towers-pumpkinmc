//! Binary serialization and deserialization for [`MapSnapshot`].

use std::collections::BTreeMap;

use crate::geometry::{Cuboid, Vec3};

use super::{MapSnapshot, SnapshotLayout};

const SNAPSHOT_MAGIC: &[u8; 8] = b"TWRSNP01";

fn put_bytes(out: &mut Vec<u8>, value: &[u8]) {
    let len = u32::try_from(value.len()).expect("snapshot field exceeds 4 GiB");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(value);
}

fn put_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

struct ByteReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ByteReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }

    fn is_finished(&self) -> bool {
        self.offset == self.bytes.len()
    }

    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .offset
            .checked_add(len)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| "snapshot is truncated".to_string())?;

        let slice = &self.bytes[self.offset..end];
        self.offset = end;

        Ok(slice)
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        let bytes = self.read_exact(4)?;

        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, String> {
        let bytes = self.read_exact(8)?;

        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    fn read_i32(&mut self) -> Result<i32, String> {
        Ok(self.read_u32()? as i32)
    }

    fn read_bytes(&mut self) -> Result<&'a [u8], String> {
        let len = usize::try_from(self.read_u32()?)
            .map_err(|_| "snapshot field length is too large".to_string())?;

        self.read_exact(len)
    }
}

impl MapSnapshot {
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(
            SNAPSHOT_MAGIC.len()
                + self.world_name.len()
                + 4
                + 6 * 4
                + 8
                + self.blocks.len() * 2
                + 8,
        );

        bytes.extend_from_slice(SNAPSHOT_MAGIC);
        put_bytes(&mut bytes, self.world_name.as_bytes());
        put_i32(&mut bytes, self.layout.min.x);
        put_i32(&mut bytes, self.layout.min.y);
        put_i32(&mut bytes, self.layout.min.z);
        put_i32(&mut bytes, self.layout.max.x);
        put_i32(&mut bytes, self.layout.max.y);
        put_i32(&mut bytes, self.layout.max.z);
        put_u64(&mut bytes, self.blocks.len() as u64);

        for &state in &self.blocks {
            bytes.extend_from_slice(&state.to_le_bytes());
        }

        put_u64(&mut bytes, self.block_entities.len() as u64);

        for (pos, nbt) in &self.block_entities {
            put_i32(&mut bytes, pos.x);
            put_i32(&mut bytes, pos.y);
            put_i32(&mut bytes, pos.z);
            put_bytes(&mut bytes, nbt);
        }

        bytes
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut reader = ByteReader::new(bytes);

        if reader.read_exact(SNAPSHOT_MAGIC.len())? != SNAPSHOT_MAGIC {
            return Err("unrecognized snapshot file format".into());
        }

        let world_name = String::from_utf8(reader.read_bytes()?.to_vec())
            .map_err(|_| "snapshot world name is not valid UTF-8".to_string())?;

        let min = Vec3::new(reader.read_i32()?, reader.read_i32()?, reader.read_i32()?);
        let max = Vec3::new(reader.read_i32()?, reader.read_i32()?, reader.read_i32()?);

        if min.x > max.x || min.y > max.y || min.z > max.z {
            return Err("snapshot area corners are inverted".into());
        }

        let layout = SnapshotLayout::from_cuboid(Cuboid::from_corners(min, max))?;
        let block_count = reader.read_u64()?;
        let block_count = usize::try_from(block_count)
            .map_err(|_| "snapshot block count is too large".to_string())?;

        if block_count != layout.volume() {
            return Err(format!(
                "snapshot is corrupted: expected {} blocks, found {block_count}",
                layout.volume()
            ));
        }

        let remaining = reader.remaining();
        let required_block_bytes = block_count
            .checked_mul(2)
            .ok_or_else(|| "snapshot block count is too large".to_string())?;

        if remaining < required_block_bytes {
            return Err("snapshot is truncated while reading block states".into());
        }

        let mut blocks = Vec::with_capacity(block_count);
        for _ in 0..block_count {
            let bytes = reader.read_exact(2)?;
            blocks.push(u16::from_le_bytes([bytes[0], bytes[1]]));
        }

        let entity_count = reader.read_u64()?;
        let entity_count = usize::try_from(entity_count)
            .map_err(|_| "snapshot block entity count is too large".to_string())?;
        let mut block_entities = BTreeMap::new();

        for _ in 0..entity_count {
            let pos = Vec3::new(reader.read_i32()?, reader.read_i32()?, reader.read_i32()?);
            let nbt = reader.read_bytes()?.to_vec();
            block_entities.insert(pos, nbt);
        }

        if !reader.is_finished() {
            return Err("snapshot contains unexpected trailing data".into());
        }

        Ok(Self {
            world_name,
            layout,
            blocks,
            block_entities,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_round_trips_through_bytes() {
        let snapshot = MapSnapshot::sample();
        let decoded = MapSnapshot::decode(&snapshot.encode()).expect("valid snapshot");

        assert_eq!(decoded, snapshot);
        assert_eq!(
            decoded.area(),
            Cuboid::from_corners(Vec3::new(2, 3, 4), Vec3::new(3, 4, 5))
        );
    }

    #[test]
    fn snapshot_decode_rejects_invalid_data() {
        let bytes = MapSnapshot::sample().encode();

        let mut wrong_magic = bytes.clone();
        wrong_magic[0] = b'X';
        assert!(MapSnapshot::decode(&wrong_magic).is_err());

        assert!(MapSnapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(MapSnapshot::decode(&[bytes.as_slice(), &[0]].concat()).is_err());
    }
}
