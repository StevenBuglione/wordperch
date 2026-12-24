import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/browse_layout.dart';
import '../ui/top_row.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'page_top.dart';
import 'phone_chrome.dart';

class NotebookViews extends StatelessWidget {
  const NotebookViews({
    required this.highlights,
    required this.switchTo,
    required this.child,
    this.highlightsFocus,
    this.create,
    this.inspect = false,
    this.leave,
    super.key,
  });
  final FocusNode? highlightsFocus;
  final VoidCallback? create, leave;
  final bool highlights, inspect;
  final ValueChanged<bool> switchTo;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    if (d.mobile && !d.short && !inspect) {
      return PageTop(
        heading: _PhoneTitle(
          highlights,
          switchTo,
          create,
          inset: false,
          leave: leave,
        ),
        child: _PhoneContent(highlights: highlights, child: child),
      );
    }
    if (d.readerChrome) {
      return Column(
        children: [
          if (!inspect &&
              (!d.short || MediaQuery.viewInsetsOf(context).bottom == 0))
            _PhoneTitle(highlights, switchTo, create, leave: leave),
          Expanded(
            child: d.panelLayout
                ? child
                : _PhoneContent(highlights: highlights, child: child),
          ),
        ],
      );
    }
    final side = tv ? 16.0 : 40.0;
    return Column(
      children: [
        if (!inspect)
          Center(
            child: ConstrainedBox(
              constraints: BoxConstraints(maxWidth: tv ? 1920 : 1500),
              child: Padding(
                padding: EdgeInsets.fromLTRB(side, tv ? 4 : 12, side, 4),
                child: Row(
                  spacing: tv ? 42 : 22,
                  children: [
                    Expanded(
                      child: Row(
                        spacing: tv ? 42 : 22,
                        children: [
                          for (final value in [false, true])
                            Flexible(
                              child: Semantics(
                                selected: value == highlights,
                                header: value == highlights,
                                child: Press(
                                  value
                                      ? context.words.notesKindHighlights
                                      : context.words.notesKindNotes,
                                  () => switchTo(value),
                                  ConstrainedBox(
                                    constraints: BoxConstraints(
                                      minHeight: tv ? 68 : 44,
                                    ),
                                    child: Center(
                                      widthFactor: 1,
                                      child: FittedBox(
                                        fit: BoxFit.scaleDown,
                                        child: text(
                                          value
                                              ? context
                                                    .words
                                                    .notesKindHighlights
                                              : context.words.appTabNotes,
                                          value == highlights
                                              ? (tv ? 44 : d.titleSize)
                                              : d.meta,
                                          bold: value == highlights,
                                          tracking: value == highlights
                                              ? -.95
                                              : 0,
                                          color: value == highlights
                                              ? white
                                              : muted,
                                          lines: 1,
                                        ),
                                      ),
                                    ),
                                  ),
                                  focusNode: value ? highlightsFocus : null,
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                    ?PhoneChrome.accountOf(context),
                  ],
                ),
              ),
            ),
          ),
        Expanded(child: child),
      ],
    );
  }
}

class _PhoneContent extends StatelessWidget {
  const _PhoneContent({required this.highlights, required this.child});
  final bool highlights;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final direction = Directionality.of(context) == TextDirection.rtl ? -1 : 1;
    return TweenAnimationBuilder<double>(
      tween: Tween(end: highlights ? 1.0 : 0.0),
      duration: motion(context, 280),
      child: child,
      builder: (_, value, list) {
        final progress = curve.transform(highlights ? value : 1 - value);
        final shift = (highlights ? .07 : -.07) * direction * (1 - progress);
        return FractionalTranslation(
          translation: Offset(shift, 0),
          child: Opacity(
            opacity: .55 + .45 * progress,
            child: ColoredBox(
              color: progress < 1
                  ? Tones.of(context).navigationCanvas
                  : Colors.transparent,
              child: list,
            ),
          ),
        );
      },
    );
  }
}

class _PhoneTitle extends StatelessWidget {
  const _PhoneTitle(
    this.highlights,
    this.switchTo,
    this.create, {
    this.inset = true,
    this.leave,
  });
  final bool highlights, inset;
  final ValueChanged<bool> switchTo;
  final VoidCallback? create, leave;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final w = context.words;
    final short = d.short;
    final side = !inset
        ? 0.0
        : short
        ? 14.0
        : d.narrow
        ? d.inset
        : d.panelLayout
        ? (d.wideBrowser ? 48.0 : 40.0)
        : 20.0;
    return Padding(
      padding: EdgeInsets.fromLTRB(side, short ? 6 : 8, side, short ? 0 : 8),
      child: TopRow(
        highlights
            ? w.notesKindHighlights
            : leave == null
            ? w.appTabNotes
            : w.pagesAll,
        landscape: d.short,
        leading: highlights
            ? GlassSurface(
                child: circle(
                  w.notesKindNotes,
                  Icons.chevron_left,
                  () => switchTo(false),
                  flat: true,
                ),
              )
            : switch (leave) {
                final leave? => GlassSurface(
                  child: circle(
                    w.commonBack,
                    Icons.chevron_left,
                    leave,
                    flat: true,
                  ),
                ),
                _ => null,
              },
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 10,
          children: [
            if (!highlights)
              GlassSurface(
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Tooltip(
                      message: w.notesKindHighlights,
                      child: circle(
                        w.notesKindHighlights,
                        Icons.highlight_outlined,
                        () => switchTo(true),
                        flat: true,
                      ),
                    ),
                    if (create != null)
                      circle(
                        w.notesNewNote,
                        Icons.edit_square,
                        create!,
                        flat: true,
                      ),
                  ],
                ),
              ),
            ?PhoneChrome.accountOf(context),
          ],
        ),
      ),
    );
  }
}
