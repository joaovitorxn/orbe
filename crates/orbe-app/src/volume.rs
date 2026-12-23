//! Os dois canais de som, tal como os botoes do rodape e os ajustes os veem: sao os
//! mesmos valores guardados, "ligado" e volume.

use crate::i18n::strings as msg;
use crate::nav::Dir;
use crate::settings::{Setting, Settings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Sfx,
    Music,
}

/// O que o botao mostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Muted,
    Low,
    On,
}

impl Channel {
    pub const ALL: [Channel; 2] = [Channel::Sfx, Channel::Music];

    /// A chave do botao no rodape.
    pub fn key(self) -> &'static str {
        match self {
            Channel::Sfx => "vol:sfx",
            Channel::Music => "vol:music",
        }
    }

    pub fn from_key(key: &str) -> Option<Channel> {
        Channel::ALL.into_iter().find(|c| c.key() == key)
    }

    /// O canal de um ajuste de som.
    pub fn of(setting: Setting) -> Option<Channel> {
        match setting {
            Setting::Sfx | Setting::SfxVolume => Some(Channel::Sfx),
            Setting::Music | Setting::MusicVolume => Some(Channel::Music),
            _ => None,
        }
    }

    pub fn setting(self) -> Setting {
        match self {
            Channel::Sfx => Setting::SfxVolume,
            Channel::Music => Setting::MusicVolume,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Channel::Sfx => 0,
            Channel::Music => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Channel::Sfx => msg::sfx(),
            Channel::Music => msg::music(),
        }
    }

    /// O desenho do botao: coluna para os efeitos, nota para a musica.
    pub fn icon(self, level: Level) -> &'static str {
        match (self, level) {
            (Channel::Sfx, Level::On) => "sound-on",
            (Channel::Sfx, Level::Low) => "sound-low",
            (Channel::Sfx, Level::Muted) => "sound-off",
            (Channel::Music, Level::On) => "note-on",
            (Channel::Music, Level::Low) => "note-low",
            (Channel::Music, Level::Muted) => "note-off",
        }
    }

    pub fn volume(self, s: &Settings) -> u8 {
        s.level(self.setting())
    }

    fn enabled(self, s: &mut Settings) -> &mut bool {
        match self {
            Channel::Sfx => &mut s.sfx,
            Channel::Music => &mut s.music,
        }
    }

    /// Ouve-se? Desligado ou a zero e o mesmo: calado.
    pub fn audible(self, s: &Settings) -> bool {
        let on = match self {
            Channel::Sfx => s.sfx,
            Channel::Music => s.music,
        };
        on && self.volume(s) > 0
    }

    pub fn shown(self, s: &Settings) -> Level {
        match self.volume(s) {
            _ if !self.audible(s) => Level::Muted,
            0..=35 => Level::Low,
            _ => Level::On,
        }
    }

    /// Poe o volume; subi-lo volta a ligar o canal.
    pub fn set(self, s: &mut Settings, volume: u8) {
        if volume > self.volume(s) {
            *self.enabled(s) = true;
        }
        s.set_level(self.setting(), volume);
    }

    /// Mais um passo para cima ja no maximo tambem volta a ligar.
    pub fn unmute(self, s: &mut Settings) {
        *self.enabled(s) = true;
    }

    /// Calar ou voltar a ouvir. O volume fica guardado; se estava a zero volta a
    /// `remembered`.
    pub fn toggle(self, s: &mut Settings, remembered: u8) {
        if self.audible(s) {
            *self.enabled(s) = false;
            return;
        }
        *self.enabled(s) = true;
        if self.volume(s) == 0 {
            s.set_level(self.setting(), remembered.max(5));
        }
    }
}

/// O que uma seta faz com o foco num botao de som.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrow {
    /// Um passo no volume.
    Change(i8),
    /// Ao outro botao.
    To(Channel),
    /// De volta ao ecra, de onde se veio.
    Leave,
}

pub fn arrow(channel: Channel, dir: Dir) -> Arrow {
    match (channel, dir) {
        (_, Dir::Up) => Arrow::Change(1),
        (_, Dir::Down) => Arrow::Change(-1),
        (Channel::Sfx, Dir::Right) => Arrow::To(Channel::Music),
        (Channel::Music, Dir::Left) => Arrow::To(Channel::Sfx),
        (Channel::Sfx, Dir::Left) | (Channel::Music, Dir::Right) => Arrow::Leave,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Persist;

    #[test]
    fn muting_keeps_the_volume_and_zero_looks_muted() {
        for c in Channel::ALL {
            let mut s = Settings::default();
            let before = c.volume(&s);
            assert_eq!(c.shown(&s), Level::On);
            c.toggle(&mut s, 5);
            assert_eq!((c.audible(&s), c.volume(&s)), (false, before));
            assert_eq!(c.shown(&s), Level::Muted);
            c.toggle(&mut s, 5);
            assert_eq!((c.audible(&s), c.volume(&s)), (true, before));
            s.set_level(c.setting(), 20);
            assert_eq!(c.shown(&s), Level::Low);
            s.set_level(c.setting(), 0);
            assert_eq!(c.shown(&s), Level::Muted);
            // Subir o volume volta a ligar; um clique a zero repoe o que se lembrava.
            c.toggle(&mut s, 45);
            assert_eq!((c.audible(&s), c.volume(&s)), (true, 45));
            c.toggle(&mut s, 45);
            c.set(&mut s, 50);
            assert!(c.audible(&s));
        }
    }

    #[test]
    fn only_raising_the_volume_unmutes() {
        let mut s = Settings::default();
        Channel::Music.toggle(&mut s, 60);
        let same = s.music_volume;
        Channel::Music.set(&mut s, same);
        Channel::Music.set(&mut s, same - 20);
        assert!(!s.music);
        Channel::Music.set(&mut s, same - 15);
        assert!(s.music);
        assert_eq!(Channel::Music.shown(&s), Level::On);
    }

    /// Os botoes e os ajustes leem e gravam as mesmas chaves.
    #[test]
    fn both_views_share_the_stored_values() {
        let persist = Persist::memory();
        let mut s = Settings::default();
        Channel::Sfx.toggle(&mut s, 70);
        s.set_level(Setting::MusicVolume, 15);
        for (k, v) in s.entries() {
            persist.set_setting(k, &v);
        }
        let back = Settings::load(|k| persist.setting(k));
        assert_eq!(back.level(Setting::SfxVolume), 70);
        assert_eq!(back.level(Setting::MusicVolume), 15);
        assert!(!Channel::Sfx.audible(&back) && Channel::Music.audible(&back));
        assert_eq!(Channel::of(Setting::Sfx), Some(Channel::Sfx));
        assert_eq!(Channel::of(Setting::MusicVolume), Some(Channel::Music));
    }

    #[test]
    fn arrows_never_trap_the_focus() {
        for c in Channel::ALL {
            assert_eq!(arrow(c, Dir::Up), Arrow::Change(1));
            assert_eq!(arrow(c, Dir::Down), Arrow::Change(-1));
            // Com no maximo dois toques para um lado sai-se dos botoes.
            for side in [Dir::Left, Dir::Right] {
                let mut at = c;
                let mut out = false;
                for _ in 0..2 {
                    match arrow(at, side) {
                        Arrow::To(next) => at = next,
                        Arrow::Leave => out = true,
                        Arrow::Change(_) => unreachable!(),
                    }
                    if out {
                        break;
                    }
                }
                assert!(out, "{c:?} {side:?}");
            }
            assert_eq!(Channel::from_key(c.key()), Some(c));
        }
    }
}
