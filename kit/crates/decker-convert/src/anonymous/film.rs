//! MP4 videos without the place, the date and the telephone they were filmed with.
//!
//! An MP4 is a tree of boxes: a length, a name of four letters, a content. What describes the
//! film is in boxes of its own (`udta`, `meta`, `uuid`), which become empty ones of the same
//! length (`free`): the film itself is found by its place in the file, so nothing may move.

/// Why a film could not be cleaned.
const DAMAGED: &str = "it could not be read to its end";

/// The film, without what describes it.
pub(super) fn clean(content: &[u8]) -> Result<Vec<u8>, String> {
    let mut film = content.to_vec();
    clean_boxes(&mut film)?;
    Ok(film)
}

/// Cleans the boxes that stand one after the other in `boxes`.
fn clean_boxes(boxes: &mut [u8]) -> Result<(), String> {
    let mut at = 0;
    while at < boxes.len() {
        let head = boxes.get(at..at + 8).ok_or(DAMAGED)?;
        let name = [head[4], head[5], head[6], head[7]];
        let (start, length) = match u32::from_be_bytes([head[0], head[1], head[2], head[3]]) {
            // Up to the end of the file.
            0 => (8, boxes.len() - at),
            // A long one: its length follows its name.
            1 => {
                let long: [u8; 8] = boxes.get(at + 8..at + 16).and_then(|long| long.try_into().ok()).ok_or(DAMAGED)?;
                (16, usize::try_from(u64::from_be_bytes(long)).map_err(|_| DAMAGED)?)
            }
            length => (8, usize::try_from(length).map_err(|_| DAMAGED)?),
        };
        let end = at.checked_add(length).filter(|end| *end <= boxes.len() && length >= start).ok_or(DAMAGED)?;
        let content = &mut boxes[at + start..end];
        match &name {
            b"moov" | b"trak" | b"mdia" => clean_boxes(content)?,
            b"udta" | b"meta" | b"uuid" => {
                content.fill(0);
                boxes[at + 4..at + 8].copy_from_slice(b"free");
            }
            // Their first byte says whether the two dates after it take four bytes each or eight.
            b"mvhd" | b"tkhd" | b"mdhd" => {
                let dates = if content.first() == Some(&1) { 4..20 } else { 4..12 };
                content.get_mut(dates).ok_or(DAMAGED)?.fill(0);
            }
            _ => {}
        }
        at = end;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box: its length, its name, its content.
    fn one(name: &[u8], content: &[u8]) -> Vec<u8> {
        let length = u32::try_from(content.len() + 8).expect("short").to_be_bytes();
        [&length, name, content].concat()
    }

    #[test]
    fn the_film_does_not_move_and_what_describes_it_is_gone() {
        let head = one(b"mvhd", &[0, 0, 0, 0, 9, 9, 9, 9, 8, 8, 8, 8, 1, 2]);
        let track = one(b"trak", &one(b"udta", b"Ana's telephone"));
        let film = one(b"mdat", b"udta: pixels");
        let whole = [one(b"ftyp", b"isom"), one(b"moov", &[head, track].concat()), film.clone()].concat();
        let clean = clean(&whole).expect("cleaned");
        assert_eq!(clean.len(), whole.len());
        assert!(clean.ends_with(&film));
        assert!(!clean.windows(3).any(|three| three == b"Ana"));
        assert!(!clean.contains(&9) && !clean.windows(4).any(|dates| dates == [8, 8, 8, 8]));
        assert!(super::clean(&whole[..whole.len() - 3]).is_err());
    }
}
