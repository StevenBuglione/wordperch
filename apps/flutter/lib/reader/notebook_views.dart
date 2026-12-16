import 'i18n/language.dart';
import 'package:flutter/material.dart';
import '../kit.dart';
import 'components.dart';

/// The same two views as the reader notebook. Keep filter state out of URLs.
class NotebookViews extends StatelessWidget {
  const NotebookViews({
    required this.highlights,
    required this.switchTo,
    required this.child,
    this.highlightsFocus,
    super.key,
  });
  final FocusNode? highlightsFocus;
  final bool highlights;
  final ValueChanged<bool> switchTo;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    return Column(
      children: [
        if (!d.short || MediaQuery.viewInsetsOf(context).bottom == 0)
          Padding(
            padding: EdgeInsets.only(top: tv ? 12 : 0, bottom: d.short ? 0 : 8),
            child: DecoratedBox(
              decoration: pane(),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (final marked in [false, true])
                    Semantics(
                      selected: marked == highlights,
                      child: Press(
                        marked
                            ? context.words.notesKindHighlights
                            : context.words.notesKindNotes,
                        () => switchTo(marked),
                        focusNode: marked ? highlightsFocus : null,
                        Container(
                          padding: EdgeInsets.symmetric(
                            horizontal: tv ? 34 : 18,
                            vertical: tv ? 17 : 10,
                          ),
                          decoration: BoxDecoration(
                            borderRadius: BorderRadius.circular(80),
                            color: marked == highlights
                                ? Colors.white
                                : Colors.transparent,
                          ),
                          child: text(
                            marked
                                ? context.words.notesKindHighlights
                                : context.words.notesKindNotes,
                            tv ? 26 : 15,
                            bold: true,
                            color: marked == highlights
                                ? Colors.black
                                : Colors.white,
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        Expanded(child: child),
      ],
    );
  }
}
