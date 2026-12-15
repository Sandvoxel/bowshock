//! `forward!`: the `Widget` methods of a wrapper around one `content: Element` that pass straight through to it. A wrapper lists the
//! ones it leaves alone and writes the rest itself.

macro_rules! forward {
    ($($method:ident),* $(,)?) => { $( forward!(@ $method); )* };
    (@ diff) => {
        fn diff(&mut self, tree: &mut iced::advanced::widget::Tree) {
            tree.diff_children(std::slice::from_mut(&mut self.content));
        }
    };
    (@ size) => {
        fn size(&self) -> iced::Size<iced::Length> {
            self.content.size()
        }
    };
    (@ layout) => {
        fn layout(&mut self, tree: &mut iced::advanced::widget::Tree, renderer: &iced::Renderer, limits: &iced::advanced::layout::Limits) {
            self.content.layout(&mut tree.children[0], renderer, limits);
            tree.size = tree.children[0].size;
        }
    };
    (@ operate) => {
        fn operate(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            layout: iced::advanced::layout::Layout,
            viewport: &iced::Rectangle,
            renderer: &iced::Renderer,
            operation: &mut dyn iced::advanced::widget::Operation,
        ) {
            self.content.operate(&mut tree.children[0], layout, viewport, renderer, operation);
        }
    };
    (@ update) => {
        fn update(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            event: &iced::Event,
            layout: iced::advanced::layout::Layout,
            cursor: iced::mouse::Cursor,
            renderer: &iced::Renderer,
            shell: &mut iced::advanced::Shell<'_, M>,
            viewport: &iced::Rectangle,
        ) {
            self.content.update(&mut tree.children[0], event, layout, cursor, renderer, shell, viewport);
        }
    };
    (@ draw) => {
        fn draw(
            &self,
            tree: &iced::advanced::widget::Tree,
            renderer: &mut iced::Renderer,
            theme: &iced::Theme,
            style: &iced::advanced::renderer::Style,
            layout: iced::advanced::layout::Layout,
            cursor: iced::mouse::Cursor,
            viewport: &iced::Rectangle,
        ) {
            self.content.draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        }
    };
    (@ mouse_interaction) => {
        fn mouse_interaction(
            &self,
            tree: &iced::advanced::widget::Tree,
            layout: iced::advanced::layout::Layout,
            cursor: iced::mouse::Cursor,
            viewport: &iced::Rectangle,
            renderer: &iced::Renderer,
        ) -> iced::mouse::Interaction {
            self.content.mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
        }
    };
    (@ overlay) => {
        fn overlay<'b>(
            &'b mut self,
            tree: &'b mut iced::advanced::widget::Tree,
            layout: iced::advanced::layout::Layout,
            renderer: &iced::Renderer,
            viewport: &iced::Rectangle,
            translation: iced::Vector,
            window: iced::Size,
        ) -> Vec<iced::advanced::overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
            self.content.overlay(&mut tree.children[0], layout, renderer, viewport, translation, window)
        }
    };
}

pub(crate) use forward;
