import 'package:material_ui/material_ui.dart';

import '../kit.dart';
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
    this.create,
    this.inspect = false,
    this.leave,
    super.key,
  });

  final VoidCallback? create, leave;
  final bool highlights, inspect;
  final ValueChanged<bool> switchTo;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);

    if (d.mobile && !inspect) {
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
    return Column(
      children: [
        if (!inspect &&
            (!d.short || MediaQuery.viewInsetsOf(context).bottom == 0))
          _PhoneTitle(highlights, switchTo, create, leave: leave),
        Expanded(
          child: _PhoneContent(highlights: highlights, child: child),
        ),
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
