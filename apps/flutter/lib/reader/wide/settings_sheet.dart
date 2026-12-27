import 'package:material_ui/material_ui.dart';

import '../../ui/reader_sheet.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import '../settings/route.dart';

Future<T?> openSettingsForm<T>(
  BuildContext context,
  Widget page, {
  double height = 640,
}) => SettingsPane.holds(context)
    ? showReaderSheet<T>(
        context: context,
        rounded: true,
        backgroundColor: preferenceBackground(context, sheet: true),
        constraints: BoxConstraints(maxWidth: 480, maxHeight: height),
        builder: (_) => SettingsForm(child: page),
      )
    : openPreference<T>(context, page);
