import 'package:flutter/material.dart';
import '../../kit.dart';
import 'conversation_frame.dart';
import '../../presets.dart';

/// The transcript, header and composer share one reading width. Only the
/// accompanying visual scrolls in the other column.
class FigureCompanion extends StatelessWidget {
  const FigureCompanion(
    this.d, {
    required this.transcript,
    required this.panel,
    required this.wide,
    required this.hide,
    required this.toggle,
    super.key,
  });
  final Display d;
  final Widget transcript, panel;
  final bool wide;
  final VoidCallback hide, toggle;
  @override
  Widget build(BuildContext context) {
    final side = chatInset(d, true);
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (!wide) ...[
          Expanded(child: transcript),
          gap(d.w < 1100 ? 16 : 28),
        ] else
          gap(side),
        Container(
          width: wide ? d.w - 2 * side : d.w * .48,
          margin: EdgeInsets.only(
            top: d.header,
            bottom: d.bottom + (d.h < 700 ? 5 : 22),
            right: side,
          ),
          decoration: pane(
            radius: 22,
            fill: const Color(0x0cffffff),
            line: const Color(0x14ffffff),
          ),
          child: Column(
            children: [
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  circle(
                    wide ? 'Restore size' : 'Expand',
                    wide ? Icons.close_fullscreen : Icons.open_in_full,
                    toggle,
                    flat: true,
                  ),
                  circle('Hide details', Icons.close, hide, flat: true),
                  gap(6),
                ],
              ),
              Expanded(
                child: Center(
                  child: SingleChildScrollView(
                    primary: false,
                    padding: EdgeInsets.symmetric(
                      horizontal: d.w < 1120 ? 16 : 30,
                      vertical: 12,
                    ),
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 880),
                      child: panel,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
