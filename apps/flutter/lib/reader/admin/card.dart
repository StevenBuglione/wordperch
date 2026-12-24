import 'package:material_ui/material_ui.dart';

import '../../ui/glass_menu.dart';
import '../i18n/language.dart';
import 'common.dart';

class OwnerChoice {
  const OwnerChoice(
    this.label,
    this.icon,
    this.run, {
    this.destructive = false,
  });
  final String label;
  final IconData icon;
  final VoidCallback run;
  final bool destructive;
}

class OwnerCard extends StatelessWidget {
  const OwnerCard(
    this.heading, {
    this.details = const [],
    this.choices = const [],
    super.key,
  });
  final Widget heading;
  final List<Widget> details;
  final List<OwnerChoice> choices;

  Widget _button(BuildContext context, OwnerChoice choice) => TextButton(
    style: choice.destructive ? destructiveStyle(context) : null,
    onPressed: choice.run,
    child: Text(choice.label),
  );

  Future<void> _open(BuildContext anchor) async {
    final chosen = await showGlassMenu<OwnerChoice>(
      anchor,
      dismiss: anchor.words.commonClose,
      width: 248,
      items: [
        for (final choice in choices)
          GlassMenuItem(
            choice,
            choice.label,
            choice.icon,
            destructive: choice.destructive,
          ),
      ],
    );
    if (anchor.mounted) chosen?.run();
  }

  @override
  Widget build(BuildContext context) {
    final menu = displayOf(context).readerChrome && choices.length > 1;
    return panel([
      if (menu)
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(child: heading),
            const SizedBox(width: 12),
            Builder(
              builder: (anchor) => circle(
                context.words.readerMore,
                Icons.more_horiz,
                () => _open(anchor),
                menu: true,
              ),
            ),
          ],
        )
      else
        heading,
      ...details,
      if (!menu && choices.isNotEmpty)
        actions([for (final choice in choices) _button(context, choice)]),
    ]);
  }
}

class CardHeading extends StatelessWidget {
  const CardHeading(this.title, [this.details = const [], Key? key])
    : super(key: key);
  final String title;
  final List<String?> details;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(title, displayOf(context).readerChrome ? 17 : 18, bold: true),
      for (final detail in details.nonNulls)
        if (detail.isNotEmpty) Text(detail),
    ],
  );
}
