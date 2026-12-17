import 'package:flutter/material.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../ui/wp_glyph.dart';

class ReaderQuestion extends StatelessWidget {
  const ReaderQuestion(this.d, this.prompt, {super.key});
  final Display d;
  final String prompt;
  @override
  Widget build(BuildContext context) {
    if (d.couch || d.short) {
      return text(prompt, d.couch ? 32 : 15, color: muted);
    }
    return Align(
      alignment: Alignment.centerRight,
      child: FractionallySizedBox(
        widthFactor: .93,
        child: Align(
          alignment: Alignment.centerRight,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 13),
            decoration: pane(radius: 25, fill: const Color(0x20ffffff)),
            child: text(prompt, d.wide ? 20 : 17, height: 1.3),
          ),
        ),
      ),
    );
  }
}

class TurnAction extends StatelessWidget {
  const TurnAction(
    this.d,
    this.name,
    this.icon,
    this.run, {
    this.primary = true,
    super.key,
  });
  final Display d;
  final String name;
  final IconData icon;
  final VoidCallback run;
  final bool primary;
  @override
  Widget build(BuildContext context) {
    if (d.couch) return action(name, icon, run, primary: primary, tv: true);
    final small = d.short || d.w <= 402;
    final color = primary ? base : muted;
    return Press(
      name,
      run,
      Container(
        constraints: const BoxConstraints(minHeight: 46),
        decoration: primary ? pane(fill: white) : null,
        padding: EdgeInsets.symmetric(
          horizontal: primary ? (small ? 14 : 21) : 6,
          vertical: 6,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: primary ? 8 : 7,
          children: [
            WpGlyph(
              icon,
              size: primary ? (d.split ? 21 : 19) : 18,
              color: color,
            ),
            text(
              name,
              primary ? (small ? 15 : 17) : 16,
              color: color,
              weight: primary ? FontWeight.w500 : FontWeight.w400,
            ),
          ],
        ),
      ),
    );
  }
}

/// Matches the reading link in the Kotlin review controls.
class TurnLink extends StatelessWidget {
  const TurnLink(this.label, this.icon, this.run, {super.key});
  final String label;
  final IconData icon;
  final VoidCallback run;
  @override
  Widget build(BuildContext context) => Press(
    label,
    run,
    Container(
      constraints: const BoxConstraints(minHeight: 44),
      padding: const EdgeInsets.symmetric(horizontal: 6),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 9,
        children: [
          WpGlyph(icon, size: 19, color: gold),
          Flexible(child: text(label, 16, color: gold)),
          const WpGlyph(Icons.chevron_right, size: 15, color: gold),
        ],
      ),
    ),
  );
}
