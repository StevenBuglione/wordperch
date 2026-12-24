import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'heading.dart';
import 'phone_rows.dart';
import 'route.dart';

class PhoneChoice<T> extends StatelessWidget {
  const PhoneChoice(
    this.label,
    this.values,
    this.current,
    this.change, {
    this.help,
    this.preview = false,
    this.fallback,
    super.key,
  });
  final String label;
  final bool preview;
  final Map<T, String> values;
  final T? current;
  final ValueChanged<T> change;
  final String? help, fallback;
  bool get local => !preview && values.isNotEmpty && values.length <= 8;
  @override
  Widget build(BuildContext context) => PhoneRow(
    label,
    value: values[current] ?? fallback,
    disclosure: !local,
    menu: local,
    trailing: local
        ? WpGlyph(
            Icons.unfold_more,
            size: 18,
            color: Tones.of(context).secondary,
          )
        : null,
    onTap: () async {
      final next = await pickPreference(
        context,
        label,
        values,
        current,
        help: help,
        local: local,
      );
      if (context.mounted && next != null && next != current) change(next);
    },
  );
}

Future<T?> pickPreference<T>(
  BuildContext context,
  String title,
  Map<T, String> values,
  T? current, {
  String? help,
  bool local = false,
}) {
  if (local) {
    return showGlassPopover<T>(
      context,
      width: 286,
      origin: AlignmentDirectional.topEnd,
      dismiss: context.words.commonClose,
      builder: (c) => Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          GlassMenuChoices<T>([
            for (final choice in values.entries)
              GlassMenuItem(
                choice.key,
                choice.value,
                null,
                checked: current == choice.key,
              ),
          ], heading: title),
          if (help != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 4, 12, 10),
              child: text(
                help,
                14,
                color: Tones.of(c).secondary,
                height: 1.28,
                phone: PhoneText.second,
              ),
            ),
        ],
      ),
    );
  }
  Widget buildPage(BuildContext c) => PhoneSettingsPage(title, [
    PhoneGroup([
      for (final entry in values.entries)
        PhoneRow(
          entry.value,
          disclosure: false,
          selected: entry.key == current,
          trailing: PhoneCheck(entry.key == current),
          onTap: () => Navigator.of(c).pop(entry.key),
        ),
    ], footer: help),
  ]);
  final reduced = motion(context, 320) == Duration.zero;
  final parent = ModalRoute.of(context);
  return Navigator.of(context).push<T>(
    SettingsDetail<T>(
      builder: buildPage,
      title: title,
      reduced: reduced,
      sheet: parent is SettingsDetail && parent.sheet,
    ),
  );
}
