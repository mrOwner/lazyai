use super::{
    Direction, Effect, MatchStep, Mode, NormalMode, Operator, Pos, Scope, Selection, SelectionKind,
    Token, select_object,
};

impl NormalMode {
    pub(super) fn feed_visual(&mut self, token: Token, kind: SelectionKind, anchor: Pos) -> Effect {
        let selection = Selection::new(anchor, self.cursor, kind);
        match token {
            Token::Count(digit) => self.push_digit(digit),
            Token::Motion(motion) => {
                self.move_by(motion);
                self.count = None;
            }
            Token::Yank => return self.operate(Operator::Yank, selection),
            Token::Quote => return self.operate(Operator::Quote, selection),
            Token::YankLine => {
                let lines = Selection::new(selection.start, selection.end, SelectionKind::Line);
                return self.operate(Operator::Yank, lines);
            }
            Token::VisualChar => self.toggle_visual(kind, SelectionKind::Char, anchor),
            Token::VisualLine => self.toggle_visual(kind, SelectionKind::Line, anchor),
            Token::VisualBlock => self.toggle_visual(kind, SelectionKind::Block, anchor),
            Token::Inner => {
                self.mode = Mode::VisualObject {
                    kind,
                    anchor,
                    scope: Scope::Inner,
                }
            }
            Token::Around => {
                self.mode = Mode::VisualObject {
                    kind,
                    anchor,
                    scope: Scope::Around,
                }
            }
            Token::SearchForward => return self.start_search(Direction::Forward),
            Token::SearchBackward => return self.start_search(Direction::Backward),
            Token::NextMatch => self.repeat_match(MatchStep::Next),
            Token::PrevMatch => self.repeat_match(MatchStep::Previous),
            Token::Hint => return self.finish(Effect::StartHints),
            Token::Jump => return self.start_jump(),
            Token::Open => {
                let text = selection.text(&self.grid).trim().to_string();
                return self.finish(Effect::Open(Some(text).filter(|t| !t.is_empty())));
            }
            Token::Cancel => return self.finish(Effect::None),
            Token::ExitToInsert => return self.finish(Effect::ExitToInsert),
            Token::FocusLeft => return self.finish(Effect::FocusLeft),
            Token::Object(_) => {}
        }
        Effect::None
    }

    pub(super) fn feed_visual_object(
        &mut self,
        token: Token,
        kind: SelectionKind,
        anchor: Pos,
        scope: Scope,
    ) -> Effect {
        let Token::Object(object) = token else {
            self.mode = Mode::Visual { kind, anchor };
            return Effect::None;
        };
        match select_object(&self.grid, self.cursor, object, scope) {
            Some(selection) => {
                self.mode = Mode::Visual {
                    kind: selection.kind,
                    anchor: selection.start,
                };
                self.set_cursor(selection.end);
            }
            None => self.mode = Mode::Visual { kind, anchor },
        }
        Effect::None
    }

    pub(super) fn start_visual(&mut self, kind: SelectionKind) {
        self.mode = Mode::Visual {
            kind,
            anchor: self.cursor,
        };
    }

    pub(super) fn toggle_visual(
        &mut self,
        current: SelectionKind,
        wanted: SelectionKind,
        anchor: Pos,
    ) {
        self.mode = if current == wanted {
            Mode::Normal
        } else {
            Mode::Visual {
                kind: wanted,
                anchor,
            }
        };
    }
}
