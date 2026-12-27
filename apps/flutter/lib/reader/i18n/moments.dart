import 'package:material_ui/material_ui.dart';

String dayAndTime(BuildContext context, DateTime at) {
  final said = MaterialLocalizations.of(context);
  final time = said.formatTimeOfDay(
    TimeOfDay.fromDateTime(at),
    alwaysUse24HourFormat: MediaQuery.alwaysUse24HourFormatOf(context),
  );
  return '${said.formatShortDate(at)}, $time';
}
