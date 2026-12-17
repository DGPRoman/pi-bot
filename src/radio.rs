//! Radio commands: parse text, run it against a [`Player`], build the reply.
use crate::player::Player;
use std::io;

pub const HELP: &str = "\
Radio:
/now - what is playing
/list - stations
/play N - play station N (or just send N)
/play - resume
/stop - stop
/next, /prev - next / previous station
/vol [0-100] - show or set the volume";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Now,
    List,
    Play(Option<usize>),
    Stop,
    Step(i64),
    Volume(Option<u8>),
}

/// Parse a message. `Err` carries a usage hint for the user.
pub fn parse(text: &str) -> Option<Result<Command, String>> {
    parse_inner(text).transpose()
}

fn parse_inner(text: &str) -> Result<Option<Command>, String> {
    let text = text.trim();
    let (cmd, arg) = text
        .split_once(char::is_whitespace)
        .map_or((text, ""), |(c, a)| (c, a.trim()));
    // "/play@SomeBot 3" in group chats
    let cmd = cmd.split('@').next().unwrap_or(cmd);
    let station = |s: &str| match s.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n),
        _ => Err("station number, e.g. /play 2".to_string()),
    };
    Ok(Some(match cmd {
        "/now" => Command::Now,
        "/list" => Command::List,
        "/play" if arg.is_empty() => Command::Play(None),
        "/play" => Command::Play(Some(station(arg)?)),
        n if n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() => {
            Command::Play(Some(station(n)?))
        }
        "/stop" => Command::Stop,
        "/next" => Command::Step(1),
        "/prev" => Command::Step(-1),
        "/vol" if arg.is_empty() => Command::Volume(None),
        "/vol" => match arg.trim_end_matches('%').parse::<u8>() {
            Ok(v) if v <= 100 => Command::Volume(Some(v)),
            _ => return Err("volume is 0-100, e.g. /vol 40".into()),
        },
        _ => return Ok(None),
    }))
}

/// Run `cmd` and return the reply text.
pub fn run(cmd: Command, p: &mut impl Player) -> io::Result<String> {
    match cmd {
        Command::Now => now(p),
        Command::List => {
            let names = p.stations()?;
            let cur = p.status()?.pos;
            Ok(names
                .iter()
                .enumerate()
                .map(|(i, n)| format!("{}{} {n}", if Some(i) == cur { "▶ " } else { "" }, i + 1))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        Command::Play(None) => {
            p.play(None)?;
            now(p)
        }
        Command::Play(Some(n)) => {
            let total = p.stations()?.len();
            if n > total {
                return Ok(format!("there are stations 1-{total}"));
            }
            p.play(Some(n - 1))?;
            now(p)
        }
        Command::Stop => {
            p.stop()?;
            Ok("■ stopped".into())
        }
        Command::Step(d) => {
            let total = p.stations()?.len().max(1) as i64;
            let pos = p.status()?.pos.unwrap_or(0) as i64;
            p.play(Some((pos + d).rem_euclid(total) as usize))?;
            now(p)
        }
        Command::Volume(None) => Ok(volume_line(p.status()?.volume)),
        Command::Volume(Some(v)) => {
            p.set_volume(v)?;
            Ok(volume_line(Some(v)))
        }
    }
}

fn volume_line(v: Option<u8>) -> String {
    v.map_or_else(|| "🔊 no volume control".into(), |v| format!("🔊 {v}%"))
}

fn now(p: &mut impl Player) -> io::Result<String> {
    let s = p.status()?;
    let names = p.stations().unwrap_or_default();
    let station = s
        .pos
        .and_then(|i| names.get(i).cloned())
        .filter(|n| !n.contains("://"))
        .or_else(|| (!s.name.is_empty()).then(|| s.name.clone()))
        .unwrap_or_else(|| "?".into());
    let mut out = format!("{} {station}", if s.playing { "▶" } else { "■" });
    if s.playing && !s.title.is_empty() {
        out.push_str(&format!("\n🎵 {}", s.title));
    }
    out.push('\n');
    out.push_str(&volume_line(s.volume));
    if let Some(e) = s.error {
        out.push_str(&format!("\n⚠ {e}"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Status;

    #[test]
    fn parses() {
        assert_eq!(parse("/now"), Some(Ok(Command::Now)));
        assert_eq!(parse("/play@RadioBot 3"), Some(Ok(Command::Play(Some(3)))));
        assert_eq!(parse("2"), Some(Ok(Command::Play(Some(2)))));
        assert_eq!(parse("/play"), Some(Ok(Command::Play(None))));
        assert_eq!(parse("/vol 40%"), Some(Ok(Command::Volume(Some(40)))));
        assert!(matches!(parse("/vol 140"), Some(Err(_))));
        assert!(matches!(parse("/play 0"), Some(Err(_))));
        assert_eq!(parse("hello"), None);
        assert_eq!(parse("/status"), None);
    }

    #[derive(Default)]
    struct Fake {
        playing: bool,
        pos: usize,
        volume: u8,
    }

    impl Player for Fake {
        fn status(&mut self) -> io::Result<Status> {
            Ok(Status {
                playing: self.playing,
                pos: Some(self.pos),
                volume: Some(self.volume),
                title: "Artist - Song".into(),
                ..Default::default()
            })
        }
        fn stations(&mut self) -> io::Result<Vec<String>> {
            Ok(vec!["A".into(), "B".into(), "C".into()])
        }
        fn play(&mut self, pos: Option<usize>) -> io::Result<()> {
            self.pos = pos.unwrap_or(self.pos);
            self.playing = true;
            Ok(())
        }
        fn stop(&mut self) -> io::Result<()> {
            self.playing = false;
            Ok(())
        }
        fn set_volume(&mut self, v: u8) -> io::Result<()> {
            self.volume = v;
            Ok(())
        }
    }

    #[test]
    fn play_is_one_based_and_bounded() {
        let mut p = Fake::default();
        assert_eq!(
            run(Command::Play(Some(2)), &mut p).unwrap(),
            "▶ B\n🎵 Artist - Song\n🔊 0%"
        );
        assert_eq!(
            run(Command::Play(Some(9)), &mut p).unwrap(),
            "there are stations 1-3"
        );
        assert_eq!(p.pos, 1);
    }

    #[test]
    fn prev_wraps() {
        let mut p = Fake::default();
        run(Command::Step(-1), &mut p).unwrap();
        assert_eq!(p.pos, 2);
    }

    #[test]
    fn list_marks_current() {
        let mut p = Fake {
            pos: 1,
            ..Default::default()
        };
        assert_eq!(run(Command::List, &mut p).unwrap(), "1 A\n▶ 2 B\n3 C");
    }
}
