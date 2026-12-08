use crate::weather::Forecast;
use crate::{game::Game, label, render::FRAME, world::ChunkCoord, GOLD, MUTED, PANEL, TEXT};
use macroquad::prelude::*;
use std::collections::VecDeque;

#[derive(Debug, PartialEq)]
enum Command {
    Help,
    Teleport(ChunkCoord),
    Time(Option<f32>),
    Speed(Option<f32>),
    Weather(Option<Forecast>),
}

fn parse(line: &str) -> Result<Command, &'static str> {
    let arguments: Vec<_> = line
        .trim()
        .trim_start_matches('/')
        .split_whitespace()
        .collect();
    match arguments.as_slice() {
        ["help"] => Ok(Command::Help),
        ["tp", x, y] => {
            let coordinate = |value: &str| {
                value
                    .parse::<i32>()
                    .ok()
                    .filter(|number| (-16_384..=16_384).contains(number))
            };
            match (coordinate(x), coordinate(y)) {
                (Some(x), Some(y)) => Ok(Command::Teleport(ChunkCoord { x, y })),
                _ => Err("Usa coordenadas enteras de chunk entre -16384 y 16384."),
            }
        }
        ["time"] => Ok(Command::Time(None)),
        ["velocidad" | "timescale"] => Ok(Command::Speed(None)),
        ["velocidad" | "timescale", value] => value
            .parse::<f32>()
            .ok()
            .filter(|rate| (0.25..=120.0).contains(rate))
            .map(|rate| Command::Speed(Some(rate)))
            .ok_or("Usa velocidad entre 0.25 y 120."),
        ["clima"] => Ok(Command::Weather(None)),
        ["clima", option] => match *option {
            "auto" => Ok(Command::Weather(Some(Forecast::Automatic))),
            "despejado" => Ok(Command::Weather(Some(Forecast::Clear))),
            "nublado" => Ok(Command::Weather(Some(Forecast::Cloudy))),
            "lluvia" | "nieve" => Ok(Command::Weather(Some(Forecast::Precipitation))),
            _ => Err("Usa clima auto, despejado, nublado o lluvia."),
        },
        ["time", value] => {
            let (hour, minute) = value.split_once(':').unwrap_or((value, "0"));
            let hour = hour.parse::<u8>().ok().filter(|&h| h < 24);
            let minute = minute.parse::<u8>().ok().filter(|&m| m < 60);
            match (hour, minute) {
                (Some(hour), Some(minute)) => Ok(Command::Time(Some(
                    f32::from(hour) + f32::from(minute) / 60.0,
                ))),
                _ => Err("Usa time HH:MM en formato de 24 horas."),
            }
        }
        ["tp", ..] => Err("Uso: tp X Y (coordenadas de chunk)."),
        ["time", ..] => Err("Uso: time HH:MM."),
        _ => Err("Comando desconocido. Escribe help."),
    }
}

pub fn clock_text(hour: f32) -> String {
    let minutes = (hour * 60.0).floor() as u32 % 1440;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub struct Console {
    input: String,
    log: VecDeque<String>,
}

impl Default for Console {
    fn default() -> Self {
        Self {
            input: String::new(),
            log: ["Escribe help para ver los comandos.".into()].into(),
        }
    }
}

impl Console {
    fn line(&mut self, text: impl Into<String>) {
        if self.log.len() == 8 {
            self.log.pop_front();
        }
        self.log.push_back(text.into());
    }

    pub fn input(&mut self, game: &mut Game) -> bool {
        while let Some(c) = get_char_pressed() {
            if c == '|' {
                return true;
            }
            if !c.is_control() && c.is_ascii() && self.input.len() < 62 {
                self.input.push(c);
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            self.input.pop();
        }
        if !is_key_pressed(KeyCode::Enter) || self.input.trim().is_empty() {
            return false;
        }
        let line = std::mem::take(&mut self.input);
        self.line(format!("> {line}"));
        match parse(&line) {
            Ok(Command::Help) => {
                self.line("help                 Muestra los comandos");
                self.line("tp X Y               Teletransporte a un chunk");
                self.line("time [HH:MM]         Consulta o fija la hora");
                self.line("velocidad [N]        Multiplica la hora, el clima y el secado");
                self.line("clima [auto|despejado|nublado|lluvia|nieve]");
                let [north, south] = game.world.generator.snow_centers();
                self.line(format!(
                    "Nieve norte · tp {} {}   Nieve sur · tp {} {}",
                    north.x, north.y, south.x, south.y
                ));
            }
            Ok(Command::Teleport(coord)) => {
                if game.teleport(coord) {
                    self.line(format!("En el chunk {}, {}.", coord.x, coord.y));
                } else {
                    self.line("Ese chunk no tiene un lugar seguro donde aparecer.");
                }
            }
            Ok(Command::Time(hour)) => {
                if let Some(hour) = hour {
                    game.hour = hour;
                }
                self.line(format!("Hora del valle: {}", clock_text(game.hour)));
            }
            Ok(Command::Speed(rate)) => {
                if let Some(rate) = rate {
                    game.clock_rate = rate;
                }
                self.line(format!("Velocidad del mundo ×{}", game.clock_rate));
            }
            Ok(Command::Weather(forecast)) => {
                if let Some(forecast) = forecast {
                    game.world.weather.choose(forecast);
                    if forecast == Forecast::Precipitation {
                        self.line("Se nubla antes de precipitar. En la nieve caerán copos.");
                    }
                }
                let cold = game.world.generator.snow_strength(game.hero.position) >= 0.60;
                self.line(format!(
                    "Clima local · {}",
                    game.world.weather.description(cold)
                ));
            }
            Err(reason) => self.line(reason),
        }
        false
    }

    pub fn draw(&self) {
        draw_rectangle(0.0, 0.0, FRAME.x, 255.0, PANEL);
        draw_rectangle(0.0, 254.0, FRAME.x, 1.0, GOLD);
        label("Consola", 28.0, 32.0, 24, GOLD, None);
        label("Esc · Cerrar", 817.0, 29.0, 17, MUTED, None);
        for (row, line) in self.log.iter().enumerate() {
            label(line, 30.0, 55.0 + row as f32 * 21.0, 18, TEXT, None);
        }
        label(&format!("> {}_", self.input), 30.0, 239.0, 19, GOLD, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_signed_chunks_and_24_hour_clock() {
        assert_eq!(
            parse("/tp -3 5"),
            Ok(Command::Teleport(ChunkCoord { x: -3, y: 5 }))
        );
        assert_eq!(parse("time 22:30"), Ok(Command::Time(Some(22.5))));
        assert_eq!(clock_text(22.5), "22:30");
        assert!(parse("time 24:00").is_err());
        assert!(parse("tp 12000000 3").is_err());
        assert!(parse("tp -9").is_err());
        assert!(parse("lens on").is_err());
    }
}
