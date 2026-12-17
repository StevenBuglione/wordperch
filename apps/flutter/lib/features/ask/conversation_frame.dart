import 'package:flutter/material.dart';
import '../../presets.dart';

double chatInset(Display d, bool answered) {
  if (d.short) return d.side + 16;
  if (d.couch) return 120;
  if (!answered || d.mobile) return 16;
  if (d.wide) return d.w < 1200 ? 38 : 64;
  return d.split ? 44 : 20;
}

/// Header and composer belong to the conversation column. The composer
/// measures its own height, including attachments and multiline replies.
class ConversationFrame extends StatelessWidget {
  const ConversationFrame(
    this.d, {
    required this.header,
    required this.body,
    required this.answered,
    required this.hasScope,
    this.composer,
    this.remote,
    super.key,
  });
  final Display d;
  final Widget header;
  final Widget? body, composer, remote;
  final bool answered, hasScope;

  double get headerHeight {
    if (!answered || d.couch) return d.header + 2;
    if (d.mobile) return d.header + (!d.short && hasScope ? 46 : 0);
    if (d.narrow) return d.header + 114;
    return d.header + (d.h <= 650 ? 48 : 66);
  }

  @override
  Widget build(BuildContext context) {
    final typed = MediaQuery.viewInsetsOf(context).bottom > 0;
    final gutter = chatInset(d, answered);
    final bottom = typed
        ? 10.0
        : d.short
        ? d.bottom
        : d.mobile
        ? d.footer - 3
        : d.bottom + (d.h < 700 ? 5 : 22);
    return Stack(
      fit: StackFit.expand,
      children: [
        header,
        if (body != null)
          Positioned.fill(
            top: headerHeight,
            bottom: d.couch && answered
                ? bottom + 104
                : composer != null
                ? bottom
                : d.bottom + 10,
            left: gutter,
            right: gutter,
            child: Column(
              children: [
                Expanded(child: body!),
                if (composer != null)
                  Padding(
                    padding: EdgeInsets.only(
                      top: 8,
                      right: d.short && !typed ? 245 + d.side - gutter : 0,
                    ),
                    child: composer,
                  ),
              ],
            ),
          ),
        if (remote != null)
          Positioned(bottom: 72, left: 0, right: 0, child: remote!),
      ],
    );
  }
}
