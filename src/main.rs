use std::{
    collections::HashSet,
    env,
    time::{Duration, Instant},
};

use minifb::{Key, Menu, MouseButton, Window, WindowOptions};

const DEFAULT_ROWS: usize = 80;
const DEFAULT_COLS: usize = 80;

const GRID_SIZE: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Pos {
    x: usize,
    y: usize,
}

fn main() {
    let mut args = env::args().skip(1);
    let cols = match args.next().map(|x| x.parse::<usize>()) {
        Some(Ok(x)) if x > 0 => x,
        Some(Err(_)) | Some(Ok(_)) => {
            eprintln!(
                "Supplied `columns` argument is not a valid positive integer (> 0), using default {DEFAULT_COLS}"
            );
            DEFAULT_COLS
        }
        None => {
            eprintln!("Missing `columns` argument, using default {DEFAULT_COLS}");
            DEFAULT_COLS
        }
    };

    let rows = match args.next().map(|x| x.parse::<usize>()) {
        Some(Ok(x)) if x > 0 => x,
        Some(Err(_)) | Some(Ok(_)) => {
            eprintln!(
                "Supplied `rows` argument is not a valid positive integer (> 0), using default {DEFAULT_ROWS}"
            );
            DEFAULT_COLS
        }
        None => {
            eprintln!("Missing `rows` argument, using default {DEFAULT_ROWS}");
            DEFAULT_COLS
        }
    };

    let width = cols * GRID_SIZE;
    let height = rows * GRID_SIZE;

    println!("Controls: ");
    println!("\tCreate / Delete cell: Left / Right click");
    println!("\tRandomise: R");
    println!("\tClear: C");
    println!("\tIncrease update interval: S");
    println!("\tDecrease update interval: W");
    println!("\tPause / Unpause: Space");

    let mut state: HashSet<Pos> = HashSet::with_capacity(width * height / 2);
    let mut scratch = state.clone();
    let mut buffer = vec![0; width * height];
    let mut last_run = Instant::now();
    let mut u_ivl = 125;
    let mut paused = true;

    let mut window = Window::new(
        &format!("Conway's Game of Life ({cols}x{rows}) [{u_ivl}ms] [PAUSED]"),
        width,
        height,
        WindowOptions {
            borderless: false,
            title: true,
            resize: false,
            scale: minifb::Scale::X1,
            scale_mode: minifb::ScaleMode::UpperLeft,
            topmost: false,
            transparency: false,
            none: false,
        },
    )
    .expect("failed to open window");

    let mut menu = Menu::new("Simulation").expect("failed to create menu");
    menu.add_item("Pause", 0).shortcut(Key::Space, 0).build();
    menu.add_item("Clear", 1).shortcut(Key::C, 0).build();
    menu.add_item("Randomise", 2).shortcut(Key::R, 0).build();

    let mut sim_speed_menu = Menu::new("Simulation speed").expect("failed to create submenu");
    sim_speed_menu
        .add_item("Increase", 3)
        .shortcut(Key::S, 0)
        .build();
    sim_speed_menu
        .add_item("Decrease", 4)
        .shortcut(Key::W, 0)
        .build();

    menu.add_sub_menu("Simulation speed", &sim_speed_menu);

    window.add_menu(&menu);

    while window.is_open() {
        let current = Instant::now();

        proc_input(&mut window, &mut state, &mut paused, &mut u_ivl, cols, rows);

        if current - last_run > Duration::from_millis(u_ivl) && !paused {
            last_run = current;
            update(&mut state, &mut scratch, rows, cols);
        }

        render(&mut buffer, &state, width);
        window
            .update_with_buffer(&buffer, width, height)
            .expect("failed to update window");
    }
}

fn proc_input(
    window: &mut Window,
    state: &mut HashSet<Pos>,
    paused: &mut bool,
    u_ivl: &mut u64,
    cols: usize,
    rows: usize,
) {
    if let Some((mx, my)) = window.get_mouse_pos(minifb::MouseMode::Discard) {
        let mx = mx as usize;
        let my = my as usize;

        let gpos = Pos {
            x: mx / GRID_SIZE,
            y: my / GRID_SIZE,
        };

        if window.get_mouse_down(MouseButton::Right) {
            state.remove(&gpos);
        } else if window.get_mouse_down(MouseButton::Left) {
            state.insert(gpos);
        }
    }

    let menu_pressed = window.is_menu_pressed();

    if window.is_key_pressed(Key::Space, minifb::KeyRepeat::No) || menu_pressed == Some(0) {
        *paused ^= true;
        update_title(window, *u_ivl, *paused, rows, cols);
    }

    if window.is_key_pressed(Key::W, minifb::KeyRepeat::No) || menu_pressed == Some(4) {
        *u_ivl = (*u_ivl * 2).min(2000);
        update_title(window, *u_ivl, *paused, rows, cols);
    }

    if window.is_key_pressed(Key::S, minifb::KeyRepeat::No) || menu_pressed == Some(3) {
        *u_ivl = (*u_ivl / 2).max(25);
        update_title(window, *u_ivl, *paused, rows, cols);
    }

    if window.is_key_pressed(Key::C, minifb::KeyRepeat::No) || menu_pressed == Some(1) {
        state.clear();
    }

    if window.is_key_pressed(Key::R, minifb::KeyRepeat::No) || menu_pressed == Some(2) {
        for _ in 0..rand::random_range(0..cols * rows) {
            let x = rand::random_range(0..cols);
            let y = rand::random_range(0..rows);

            state.insert(Pos { x, y });
        }
    }
}

fn update_title(window: &mut Window, u_ivl: u64, paused: bool, rows: usize, cols: usize) {
    let pause_state = if paused { "PAUSED" } else { "RUNNING" };

    window.set_title(&format!(
        "Conway's Game of Life ({cols}x{rows}) [{u_ivl}ms] [{pause_state}]"
    ));
}

fn render(buffer: &mut [u32], state: &HashSet<Pos>, width: usize) {
    buffer.fill(0);
    for cell in state.iter().copied() {
        let idx = index(cell, width);

        for i in 0..10usize {
            let idx = idx + width * i;
            buffer[idx..idx + 10].fill(0x00FF0000);
        }
    }
}

fn update(state: &mut HashSet<Pos>, scratch: &mut HashSet<Pos>, rows: usize, cols: usize) {
    scratch.clear();

    for &pos in state.iter() {
        let n = neighbors(pos, state, rows, cols);
        if n == 2 || n == 3 {
            scratch.insert(pos);
        }

        for neighbor in neighbors_of(pos, rows, cols) {
            if !state.contains(&neighbor) && neighbors(neighbor, state, rows, cols) == 3 {
                scratch.insert(neighbor);
            }
        }
    }

    std::mem::swap(state, scratch);
}

fn neighbors(pos: Pos, state: &HashSet<Pos>, rows: usize, cols: usize) -> usize {
    neighbors_of(pos, rows, cols)
        .map(|x| state.get(&x).map_or(0, |_| 1))
        .sum()
}

fn neighbors_of(pos: Pos, rows: usize, cols: usize) -> impl Iterator<Item = Pos> {
    let px = pos.x as isize;
    let py = pos.y as isize;

    (-1..=1isize).flat_map(move |dx| {
        (-1..=1isize).filter_map(move |dy| {
            let dposx = px + dx;
            let dposy = py + dy;
            if !(0..cols as isize).contains(&dposx) || !(0..rows as isize).contains(&dposy) {
                return None;
            }

            let dpos = Pos {
                x: dposx as usize,
                y: dposy as usize,
            };

            (dpos != pos).then_some(dpos)
        })
    })
}

const fn index(Pos { x, y }: Pos, width: usize) -> usize {
    y * GRID_SIZE * width + x * GRID_SIZE
}
