import 'package:flutter/material.dart';

import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';

class PreferencePage extends StatelessWidget {
  const PreferencePage(this.title, this.content, {super.key});
  final String title;
  final Widget content;

  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).mobile) return Subpage(title, content);
    return Scaffold(
      body: SafeArea(
        bottom: false,
        child: Column(
          children: [
            SettingsHeading(title),
            Expanded(child: content),
          ],
        ),
      ),
    );
  }
}

class SettingsHeading extends StatelessWidget {
  const SettingsHeading(this.title, {this.inSheet = false, super.key});
  final String title;
  final bool inSheet;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final short = displayOf(context).short;
    return Padding(
      padding: EdgeInsets.fromLTRB(14, short ? 4 : 12, 14, short ? 4 : 12),
      child: Row(
        children: [
          if (inSheet)
            const SizedBox(width: 44)
          else
            circle(
              w.commonBack,
              Icons.chevron_left,
              () => Navigator.maybePop(context),
            ),
          Expanded(
            child: Semantics(
              header: true,
              child: text(
                title,
                18,
                bold: true,
                tracking: -.42,
                align: TextAlign.center,
              ),
            ),
          ),
          if (inSheet)
            circle(
              w.commonClose,
              Icons.close,
              () => Navigator.maybePop(context),
            )
          else
            const SizedBox(width: 44),
        ],
      ),
    );
  }
}
