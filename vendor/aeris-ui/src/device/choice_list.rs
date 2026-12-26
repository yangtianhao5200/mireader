//! 由卡片组成的单选列表。

use canopus_target_private::LvxEventCallback;

use crate::geometry::{DisplayProfile, Rect};

use super::{
    band_cards,
    cards::{self, CardOptions, Choice},
    lv::{self, Obj},
};

pub struct ChoiceList<const N: usize> {
    rows: [Option<Choice>; N],
}

impl<const N: usize> ChoiceList<N> {
    pub const EMPTY: Self = Self { rows: [None; N] };

    #[deprecated(note = "Use ChoiceList::new_with_options to configure each card")]
    pub unsafe fn new<'a>(
        parent: Obj,
        top: i32,
        step: i32,
        options: impl IntoIterator<Item = (&'a str, &'a str)>,
        selected: Option<usize>,
        on_select: LvxEventCallback,
    ) -> Self {
        let options = options
            .into_iter()
            .map(|(title, subtitle)| (title, subtitle, CardOptions::default()));
        unsafe { Self::new_with_options(parent, top, step, options, selected, on_select) }
    }

    pub unsafe fn new_with_options<'a>(
        parent: Obj,
        top: i32,
        step: i32,
        options: impl IntoIterator<Item = (&'a str, &'a str, CardOptions)>,
        selected: Option<usize>,
        on_select: LvxEventCallback,
    ) -> Self {
        let mut list = Self::EMPTY;
        let mut y = top;
        let band = super::is_band_11();
        let redmi = super::display_profile() == DisplayProfile::REDMI_WATCH;
        let width = cards::default_width();
        for (index, (title, subtitle, options)) in options.into_iter().take(N).enumerate() {
            let card = unsafe {
                if band {
                    let height = cards::choice_height(width, title, subtitle, options);
                    let area = Rect::new(4, y, width, height);
                    y += step.max(height + band_cards::GAP);
                    band_cards::surface(parent, area)
                } else if redmi {
                    let height = cards::choice_height(width, title, subtitle, options);
                    let area = Rect::new(4, y, width, height);
                    y += step.max(height + 8);
                    lv::card_in(parent, area)
                } else {
                    lv::card(parent, 4, top + index as i32 * step)
                }
            };
            if !card.is_null() {
                unsafe { lv::inspect_name(card, c"AerisUI.ChoiceListRow") };
                list.rows[index] = Some(unsafe {
                    Choice::single_choice(card, title, subtitle, selected == Some(index), options)
                });
                lv::bind(card, on_select, index);
            }
        }
        list
    }

    pub fn select(&mut self, index: usize) {
        for (i, choice) in self.iter_mut() {
            choice.set_selected(i == index);
        }
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (usize, &mut Choice)> {
        self.rows
            .iter_mut()
            .enumerate()
            .filter_map(|(index, choice)| choice.as_mut().map(|choice| (index, choice)))
    }
}
