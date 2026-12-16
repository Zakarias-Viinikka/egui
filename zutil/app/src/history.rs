// smart_close_event's history model: a vec of pages, the top one is shown.
// going back pops it; the first page (CircleMenu) stays put. circle levels
// inside CircleMenu still live in globals::MENU_STACK — history wraps around it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    CircleMenu,
    EditText,
    CreateText,
    EditSingleText,
    Json,
    JsonExample,
    CreateTemplate,
    EditSingleTemplate,
    FillTemplate,
    Projects,
}

pub struct History {
    pages: Vec<Page>,
}

impl History {
    pub fn new() -> Self {
        Self {
            pages: vec![Page::CircleMenu],
        }
    }

    pub fn shown(&self) -> Page {
        match self.pages.last() {
            Some(p) => *p,
            None => Page::CircleMenu,
        }
    }

    pub fn push(&mut self, page: Page) {
        if self.shown() != page {
            self.pages.push(page);
        }
    }

    pub fn pop(&mut self) -> bool {
        if self.pages.len() <= 1 {
            return false;
        }
        self.pages.pop();
        true
    }

    pub fn pop_to_root(&mut self) {
        self.pages.truncate(1);
    }
}
