import 'package:material_ui/material_ui.dart';

import '../settings/phone_rows.dart';
import 'common.dart';

Future<String?> pickOne(
  BuildContext context,
  String title,
  Map<String, String> choices,
) => showPanel<String>(
  context,
  Builder(
    builder: (context) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(title, 23, bold: true, phone: PhoneText.heading),
        ),
        gap(18),
        PhoneGroup(elevated: true, [
          for (final MapEntry(:key, :value) in choices.entries)
            PhoneRow(
              value,
              disclosure: false,
              onTap: () => Navigator.pop(context, key),
            ),
        ]),
      ],
    ),
  ),
);
