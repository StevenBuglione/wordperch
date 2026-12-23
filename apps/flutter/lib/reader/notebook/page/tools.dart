import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook/block.dart';
import '../../../kit.dart';
import '../../../ui/glass_menu.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';

IconData kindIcon(LineKind kind) => switch (kind) {
  LineKind.paragraph => Icons.short_text,
  LineKind.heading => Icons.title,
  LineKind.list => Icons.format_list_bulleted,
  LineKind.ordered => Icons.format_list_numbered,
  LineKind.checklist => Icons.checklist,
  LineKind.callout => Icons.lightbulb_outline,
  LineKind.prompt => Icons.help_outline,
  _ => Icons.format_quote,
};

String kindName(ReaderStrings w, LineKind kind) => switch (kind) {
  LineKind.paragraph => w.pagesKindText,
  LineKind.heading => w.pagesKindHeading,
  LineKind.list => w.pagesKindList,
  LineKind.ordered => w.pagesKindNumbers,
  LineKind.checklist => w.pagesKindChecklist,
  LineKind.callout => w.pagesKindCallout,
  LineKind.prompt => w.pagesKindQuestion,
  _ => w.pagesKindQuote,
};

const changeableKinds = [
  LineKind.paragraph,
  LineKind.heading,
  LineKind.list,
  LineKind.ordered,
  LineKind.checklist,
  LineKind.passage,
  LineKind.callout,
  LineKind.prompt,
];

class PageTools extends StatelessWidget {
  const PageTools({
    required this.block,
    required this.change,
    required this.list,
    required this.ask,
    required this.remove,
    required this.done,
    this.quote,
    super.key,
  });
  final PageBlock? block;
  final ValueChanged<LineKind> change;
  final VoidCallback list, ask, done;
  final VoidCallback? remove, quote;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final w = context.words;
    final now = block;
    final typed = now?.typed ?? false;
    Widget tool(
      String label,
      IconData? icon,
      VoidCallback? run, {
      Widget? child,
      bool on = false,
    }) => Expanded(
      child: Opacity(
        opacity: run == null ? .34 : 1,
        child: Semantics(
          enabled: run != null,
          selected: on ? true : null,
          child: Press(
            label,
            run ?? () {},
            SizedBox(
              height: 46,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(23),
                  color: on ? tone.ink.withValues(alpha: .13) : null,
                ),
                child: Center(
                  child: child ?? WpGlyph(icon!, size: 22, color: tone.ink),
                ),
              ),
            ),
            grow: false,
          ),
        ),
      ),
    );
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.2,
      child: GlassSurface(
        radius: 28,
        overArtwork: true,
        child: SizedBox(
          height: 56,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 5),
            child: Row(
              children: [
                Builder(
                  builder: (anchor) => tool(
                    w.pagesToolStyle,
                    null,
                    !typed
                        ? null
                        : () async {
                            final kind = await showGlassMenu<LineKind>(
                              anchor,
                              dismiss: w.commonClose,
                              origin: AlignmentDirectional.bottomStart,
                              width: 236,
                              items: [
                                for (final kind in changeableKinds)
                                  GlassMenuItem(
                                    kind,
                                    kindName(w, kind),
                                    kindIcon(kind),
                                    checked: kind == now?.kind,
                                  ),
                              ],
                            );
                            if (kind != null) change(kind);
                          },
                    child: Text(
                      'Aa',
                      style: type(
                        18,
                        weight: FontWeight.w600,
                        tracking: -.3,
                        color: tone.ink,
                      ),
                    ),
                  ),
                ),
                tool(
                  w.pagesKindList,
                  Icons.format_list_bulleted,
                  typed ? list : null,
                  on: now?.kind == LineKind.list,
                ),
                if (quote != null)
                  tool(w.pagesToolQuote, Icons.menu_book, quote),
                tool(w.pagesToolQuestion, Icons.help_outline, ask),
                tool(w.pagesDeleteLine, Icons.delete_outline, remove),
                gap(4),
                Press(
                  w.commonDone,
                  done,
                  SizedBox.square(
                    dimension: 46,
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: tone.ink,
                      ),
                      child: Center(
                        child: WpGlyph(
                          Icons.check,
                          size: 22,
                          color: tone.navigationCanvas,
                        ),
                      ),
                    ),
                  ),
                  grow: false,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
