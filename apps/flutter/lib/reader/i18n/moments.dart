import 'package:material_ui/material_ui.dart';

String clockTime(BuildContext context, TimeOfDay at) =>
    MaterialLocalizations.of(context).formatTimeOfDay(
      at,
      alwaysUse24HourFormat: MediaQuery.alwaysUse24HourFormatOf(context),
    );

String dayAndTime(BuildContext context, DateTime at) {
  final day = MaterialLocalizations.of(context).formatShortDate(at);
  return '$day, ${clockTime(context, TimeOfDay.fromDateTime(at))}';
}
