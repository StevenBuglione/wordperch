import 'notes/strip.dart';
import 'i18n/language.dart';
import 'package:flutter/material.dart';
import 'components.dart';

/// The same two views as the reader notebook. Keep filter state out of URLs.
class NotebookViews extends StatelessWidget {
  const NotebookViews({
    required this.highlights,
    required this.switchTo,
    required this.child,
    this.highlightsFocus,
    this.inspect = false,
    super.key,
  });
  final FocusNode? highlightsFocus;
  final bool highlights, inspect;
  final ValueChanged<bool> switchTo;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final side = tv
        ? 96.0
        : d.short
        ? 14.0
        : d.mobile
        ? 20.0
        : 40.0;
    return Column(
      children: [
        if (!inspect &&
            (!d.short || MediaQuery.viewInsetsOf(context).bottom == 0))
          Center(
            child: ConstrainedBox(
              constraints: BoxConstraints(maxWidth: tv ? 1920 : 1500),
              child: Padding(
                padding: EdgeInsets.fromLTRB(
                  side,
                  tv
                      ? 18
                      : d.mobile
                      ? 6
                      : 30,
                  side,
                  d.short ? 0 : 10,
                ),
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: SizedBox(
                    width: d.mobile
                        ? double.infinity
                        : tv
                        ? 440
                        : 340,
                    child: NoteStrip(
                      [
                        context.words.notesKindNotes,
                        context.words.notesKindHighlights,
                      ],
                      highlights ? 1 : 0,
                      (i) => switchTo(i == 1),
                      lastFocus: highlightsFocus,
                    ),
                  ),
                ),
              ),
            ),
          ),
        Expanded(child: child),
      ],
    );
  }
}
