import 'turn_widgets.dart';
import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../presets.dart';
import 'citation.dart';

/// The passage sits alongside the thread at desktop widths. The same text
/// occupies a centered tablet dialog, a draggable phone sheet or a TV stage.
class SourcePanel extends StatelessWidget {
  const SourcePanel(this.d, this.citation, this.close, this.read, {super.key});
  final Display d;
  final Citation citation;
  final VoidCallback close, read;

  static Future<void> present(
    BuildContext context,
    Display d,
    Citation citation,
    VoidCallback read,
  ) {
    Widget panel(BuildContext c) =>
        SourcePanel(d, citation, () => Navigator.pop(c), read);
    const surface = Color(0xff1c1c1e);
    if (d.split || d.short) {
      return showDialog<void>(
        context: context,
        useRootNavigator: false,
        useSafeArea: false,
        barrierColor: const Color(0xc4000000),
        builder: (c) => Dialog(
          backgroundColor: surface,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(26),
          ),
          insetPadding: EdgeInsets.fromLTRB(12, d.top + 10, 12, d.bottom + 10),
          constraints: const BoxConstraints(maxWidth: 490, maxHeight: 760),
          child: panel(c),
        ),
      );
    }
    return showModalBottomSheet<void>(
      context: context,
      backgroundColor: surface,
      barrierColor: const Color(0xc4000000),
      isScrollControlled: true,
      constraints: BoxConstraints(maxWidth: d.w, maxHeight: d.h - d.top - 10),
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(30)),
      ),
      builder: (c) => Padding(
        padding: EdgeInsets.only(bottom: d.bottom),
        child: panel(c),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    if (d.couch) {
      return Padding(
        padding: EdgeInsets.fromLTRB(92, d.header, 92, d.bottom + 16),
        child: Column(
          children: [
            Expanded(
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 1310),
                  child: SingleChildScrollView(
                    child: CitationText(d, citation),
                  ),
                ),
              ),
            ),
            action(
              'Return to conversation',
              Icons.chevron_left,
              close,
              primary: true,
              first: true,
              tv: true,
            ),
          ],
        ),
      );
    }
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (!d.split && !d.short)
              Container(
                margin: const EdgeInsets.only(top: 8, bottom: 4),
                width: 50,
                height: 5,
                decoration: pane(fill: const Color(0x778e8e93)),
              ),
            SizedBox(
              height: d.short ? 54 : 72,
              child: Row(
                children: [
                  action(
                    'Close',
                    Icons.close,
                    close,
                    only: true,
                    first: true,
                    surface: controlSurface(d.split),
                  ),
                  Expanded(
                    child: text(
                      'Source',
                      20,
                      bold: true,
                      align: TextAlign.center,
                    ),
                  ),
                  gap(46),
                ],
              ),
            ),
            Flexible(
              child: SingleChildScrollView(
                padding: EdgeInsets.fromLTRB(
                  12,
                  d.short ? 12 : 20,
                  12,
                  d.short ? 22 : 38,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    CitationText(d, citation),
                    TurnLink('Open in reader', Icons.menu_book, () {
                      close();
                      read();
                    }),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
