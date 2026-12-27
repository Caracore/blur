use crate::controls::default_controls;
use crate::helpers::{EditRecord, Tab};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    Select,
    SelectLine,
    SavePrompt,
    OpenPrompt,
    OpenError,
    SaveError,
    UnsavedPrompt,
}

impl Mode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Insert => "Insert",
            Self::Select => "Select",
            Self::SelectLine => "Select Line",
            Self::SavePrompt => "Save Prompt",
            Self::OpenPrompt => "Open Prompt",
            Self::OpenError => "Open Error",
            Self::SaveError => "Save Error",
            Self::UnsavedPrompt => "Unsaved Prompt",
        }
    }

    pub fn is_normal(&self) -> bool {
        *self == Self::Normal
    }

    pub fn is_insert(&self) -> bool {
        *self == Self::Insert
    }
    pub fn is_selection(&self) -> bool {
        matches!(self, Self::Select | Self::SelectLine)
    }
    pub fn is_file_prompt(&self) -> bool {
        matches!(self, Self::SavePrompt | Self::OpenPrompt)
    }
    pub fn reset(&mut self) {
        *self = Self::Normal;
    }
}

pub fn insert_mode(
    tab: &mut Tab,
    event_key: crossterm::event::KeyEvent,
    // mode: &mut i32,
    mode: Mode,
    text: &mut Vec<String>,
    filled_now: &mut String,
) -> std::io::Result<bool> {
    if !matches!(event_key.code, crossterm::event::KeyCode::Char(_)) {
        if !filled_now.is_empty() {
            let col = tab.cursor_x as usize - filled_now.len();
            tab.undo_stack.push(EditRecord::InsertString {
                row: tab.cursor_y as usize,
                col,
                text: filled_now.clone(),
            });
            tab.redo_stack.clear();
        }
        filled_now.clear();
    }
    if default_controls(event_key, &mut tab.cursor_y, &mut tab.cursor_x, text)? {
        return Ok(true);
    }
    match event_key.code {
        crossterm::event::KeyCode::Esc => {
            mode = Mode::Normal;
            return Ok(false);
        }

        crossterm::event::KeyCode::Char(c) => {
            let blen = c.len_utf8() as i32;
            tab.unsave();
            let row = tab.cursor_y as usize;
            let col = tab.cursor_x as usize;
            tab.input_box[row].insert(col, c);
            filled_now.push(c);
            tab.redo_stack.clear();
            tab.cursor_x += blen;
        }

        crossterm::event::KeyCode::Enter => {
            let y = tab.cursor_y as usize;
            let x = tab.cursor_x as usize;
            let rest = tab.input_box[y].split_off(x);
            tab.input_box.insert(y + 1, rest);
            tab.undo_stack
                .push(EditRecord::SplitLine { row: y, col: x });
            tab.redo_stack.clear();
            tab.cursor_x = 0;
            tab.cursor_y += 1;
        }
        crossterm::event::KeyCode::Tab => {
            tab.unsave();
            let row = tab.cursor_y as usize;
            let col = tab.cursor_x as usize;
            tab.input_box[row].insert_str(col, "    ");
            tab.undo_stack.push(EditRecord::InsertString {
                row,
                col,
                text: "    ".to_string(),
            });
            tab.redo_stack.clear();
            tab.cursor_x += 4;
        }
        crossterm::event::KeyCode::Delete => {
            let x = tab.cursor_x as usize;
            let y = tab.cursor_y as usize;
            tab.unsave();
            if tab.input_box[y].is_empty() && tab.input_box.len() > 1 {
                tab.input_box.remove(y);
                tab.cursor_x = 0;
                tab.undo_stack.push(EditRecord::RemoveEmptyLine { row: y });
                tab.redo_stack.clear();
            } else if x < tab.input_box[y].len() {
                let ch = tab.input_box[y].remove(x);
                tab.undo_stack
                    .push(EditRecord::DeleteChar { row: y, col: x, ch });
                tab.redo_stack.clear();
            }
        }
        crossterm::event::KeyCode::Backspace => {
            let y = tab.cursor_y as usize;
            tab.unsave();
            if tab.input_box[y].is_empty() && y > 0 {
                tab.input_box.remove(y);
                tab.undo_stack.push(EditRecord::RemoveEmptyLine { row: y });
                tab.cursor_y -= 1;
                tab.redo_stack.clear();
                tab.cursor_x = text[tab.cursor_y as usize].len() as i32;
                return Ok(true);
            }
            if tab.cursor_x > 0 {
                let x = tab.cursor_x as usize;
                if let Some((prev_idx, ch)) = tab.input_box[y][..x].char_indices().next_back() {
                    tab.input_box[y].remove(prev_idx);
                    tab.undo_stack.push(EditRecord::DeleteChar {
                        row: y,
                        col: prev_idx,
                        ch,
                    });
                    tab.redo_stack.clear();
                    tab.cursor_x -= ch.len_utf8() as i32;
                }
            } else {
                if y > 0 {
                    let current = tab.input_box.remove(y);
                    let prev_line = &mut tab.input_box[y - 1];
                    tab.cursor_y -= 1;
                    tab.cursor_x = prev_line.len() as i32;
                    prev_line.push_str(&current);
                    tab.undo_stack.push(EditRecord::MergeLine {
                        row: y - 1,
                        prev_len: tab.cursor_x as usize,
                    });
                    tab.redo_stack.clear();
                }
            }
        }
        _ => {}
    }
    Ok(true)
}

pub fn unsaved_work_mode(
    event_key: crossterm::event::KeyEvent,
    // mode: &mut i32,
    mode: Mode,
) -> std::io::Result<bool> {
    match event_key.code {
        crossterm::event::KeyCode::Char('y') => {
            return Ok(false);
        }
        _ => {
            mode = Mode::Normal;
        }
    }
    Ok(true)
}

pub fn insert_paste(tab: &mut Tab, text: &str) {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");

    tab.unsave();

    let y = tab.cursor_y as usize;
    let x = tab.cursor_x as usize;

    let mut lines = text.split('\n');

    let before = tab.input_box[y][..x].to_string();
    let after = tab.input_box[y][x..].to_string();

    let first = lines.next().unwrap_or("");

    tab.input_box[y] = format!("{}{}", before, first);

    let mut new_y = y;

    for line in lines {
        new_y += 1;
        tab.input_box.insert(new_y, line.to_string());
    }

    tab.input_box[new_y].push_str(&after);
    tab.cursor_y = new_y as i32;
    tab.cursor_x = tab.input_box[new_y].len() as i32 - after.len() as i32;
}

pub fn open_mode(
    tabs: &mut Vec<Tab>,
    tab_selector: &mut usize,
    event_key: crossterm::event::KeyEvent,
    the_command_line: &mut String,
    // mode: &mut i32,
    mode: Mode,
) -> std::io::Result<bool> {
    match event_key.code {
        crossterm::event::KeyCode::Char(c) => {
            the_command_line.push(c);
        }
        crossterm::event::KeyCode::Backspace => {
            the_command_line.pop();
        }
        crossterm::event::KeyCode::Enter => {
            let path = the_command_line.clone();
            let mut new_tab = Tab::new();

            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    new_tab.undo_stack.clear();
                    new_tab.redo_stack.clear();
                    new_tab.input_box =
                        content.clone().split('\n').map(|s| s.to_string()).collect();
                    new_tab.saved = true;
                    new_tab.highlight_cache = None;
                }
                Err(_) => {
                    new_tab.input_box = vec![String::new()];
                    new_tab.unsave();
                }
            }
            new_tab.cursor_x = 0;
            new_tab.cursor_y = 0;
            new_tab.file_name = the_command_line.clone();

            tabs.push(new_tab);
            *tab_selector = tabs.len() - 1;
            the_command_line.clear();
            mode = Mode::Normal;
        }
        crossterm::event::KeyCode::Esc => {
            the_command_line.clear();
            mode = Mode::Normal;
        }
        _ => {}
    }
    Ok(true)
}
pub fn save_mode(
    tab: &mut Tab,
    event_key: crossterm::event::KeyEvent,
    the_command_line: &mut String,
    // mode: &mut i32,
    mode: &mut Mode,
) -> std::io::Result<bool> {
    match event_key.code {
        crossterm::event::KeyCode::Char(c) => {
            the_command_line.push(c);
        }
        crossterm::event::KeyCode::Backspace => {
            the_command_line.pop();
        }
        crossterm::event::KeyCode::Enter => {
            tab.file_name = the_command_line.to_string();
            match std::fs::write(&tab.file_name, &tab.input_box.join("\n")) {
                Ok(_) => {}
                Err(_) => {
                    return Ok(false);
                }
            }
            mode = Mode::Normal;
        }
        crossterm::event::KeyCode::Esc => {
            mode = &mut Mode::Normal;
            the_command_line.clear();
        }
        _ => {}
    }
    Ok(true)
}

#[test]
fn mode_test() {
    let mut mode = Mode::default();

    assert!(mode.is_normal());

    mode = Mode::Insert;
    assert!(mode.is_insert());

    mode = Mode::SelectLine;
    assert!(mode.is_selection());

    mode = Mode::SavePrompt;
    assert!(mode.is_file_prompt());

    mode.reset();
    assert_eq!(mode, Mode::Normal);
}
//////////////////////////////////////////// DEAD CODE BURIED HERE ////////////////////////////////////////////
// #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
// pub enum Mode {
//     #[default]
//     Normal, // 0
//     Insert,        // 1
//     Select,        // 2
//     SelectLine,    // 3
//     SavePrompt,    // 10
//     OpenPrompt,    // 11
//     OpenError,     // 401
//     SaveError,     // 402
//     UnsavedPrompt, // 403
// }
// /*
// 0	Normal
// 1	Insert
// 2	Select
// 3	SelectLine
// 10	SavePrompt
// 11	OpenPrompt
// 401	OpenError
// 402	SaveError
// 403	UnsavedPrompt
// */
// impl Mode {
//     fn label(&self) -> &str {}
// }

/*
 self.label() == "Normal"
// pub fn is_insert(&self) -> bool {
    //     if self.label() == "Insert" {
    //         true
    //     } else {
    //         false
    //     }
    // }
    //
    // pub fn is_selection(&self) -> bool {
    //     if self.label() == "Select" {
    //         true
    //     } else if self.label() == "SelectLine" {
    //         true
    //     } else {
    //         false
    //     }
    // }
    //
    // pub fn is_file_prompt(&self) -> bool {
    //     if self.label() == "SavePrompt" {
    //         true
    //     } else if self.label() == "OpenPrompt" {
    //         true
    //     } else {
    //         false
    //     }
    // }
    //
    // pub fn reset(&mut self) {
    //     self::Mode::Normal;
    // }
*/
