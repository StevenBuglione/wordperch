import 'package:flutter/cupertino.dart' show CupertinoPageRoute;
import 'package:flutter/material.dart';

import '../../kit.dart';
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
    this.fallback,
    super.key,
  });
  final String label;
  final Map<T, String> values;
  final T? current;
  final ValueChanged<T> change;
  final String? help, fallback;
  @override
  Widget build(BuildContext context) => PhoneRow(
    label,
    value: values[current] ?? fallback,
    onTap: () async {
      final next = await pickPreference(
        context,
        label,
        values,
        current,
        help: help,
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
}) {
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
  if (ModalRoute.of(context) is SettingsDetail) {
    return Navigator.of(context).push<T>(
      SettingsDetail<T>(builder: buildPage, title: title, reduced: reduced),
    );
  }
  return Navigator.of(context).push<T>(
    reduced
        ? PageRouteBuilder<T>(
            pageBuilder: (c, _, _) => buildPage(c),
            transitionDuration: Duration.zero,
            reverseTransitionDuration: Duration.zero,
          )
        : CupertinoPageRoute<T>(builder: buildPage, title: title),
  );
}
