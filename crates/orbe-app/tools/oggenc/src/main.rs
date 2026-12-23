use std::{error::Error, fs, num::NonZeroU8, num::NonZeroU32, path::Path};
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [src, dst] = args.as_slice() else {
        return Err("uso: oggenc <pasta-wav> <pasta-ogg>".into());
    };
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "wav") {
            continue;
        }
        let bytes = fs::read(&path)?;
        let pcm = &bytes[44..];
        let mut left = Vec::with_capacity(pcm.len() / 4);
        let mut right = Vec::with_capacity(pcm.len() / 4);
        for f in pcm.chunks_exact(4) {
            left.push(i16::from_le_bytes([f[0], f[1]]) as f32 / 32768.0);
            right.push(i16::from_le_bytes([f[2], f[3]]) as f32 / 32768.0);
        }
        let name = path.file_stem().ok_or("sem nome")?;
        let out = Path::new(dst).join(name).with_extension("ogg");
        let mut file = fs::File::create(&out)?;
        let mut encoder = VorbisEncoderBuilder::new(
            NonZeroU32::new(44_100).ok_or("sr")?,
            NonZeroU8::new(2).ok_or("canais")?,
            &mut file,
        )?
        .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
            target_quality: 0.4,
        })
        .build()?;
        for (l, r) in left.chunks(4096).zip(right.chunks(4096)) {
            encoder.encode_audio_block([l, r])?;
        }
        encoder.finish()?;
        println!("{}", out.display());
    }
    Ok(())
}
