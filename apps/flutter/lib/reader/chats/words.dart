import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../i18n/language.dart';

String monthTitle(BuildContext context, DateTime month, DateTime now) {
  final line = MaterialLocalizations.of(context).formatMonthYear(month);
  final named = month.year == now.year
      ? line.replaceAll(RegExp(r'(\s+de)?\s+\d{4}$'), '')
      : line;
  return '${named[0].toUpperCase()}${named.substring(1)}';
}

String chatName(BuildContext context, SavedChat chat) =>
    chat.begun || chat.title == untitledChat
    ? context.words.aiNewChat
    : chat.title.isEmpty
    ? context.words.aiChatsLater
    : chat.title;

String? chatSaid(BuildContext context, SavedChat chat) => switch (chat.said) {
  unansweredChat => context.words.aiChatsNoAnswer,
  drawnAnswer => context.words.aiChatsCard,
  final said => said,
};

String chatTime(BuildContext context, DateTime at, DateTime now) {
  final locale = MaterialLocalizations.of(context);
  final days = daysSince(at, now);
  if (days <= 0) {
    return locale.formatTimeOfDay(
      TimeOfDay.fromDateTime(at),
      alwaysUse24HourFormat: MediaQuery.alwaysUse24HourFormatOf(context),
    );
  }
  if (days == 1) return context.words.aiGroupYesterday;
  if (days < 7) {
    final day = locale.formatFullDate(at).split(',').first;
    return '${day[0].toUpperCase()}${day.substring(1)}';
  }
  final short = locale.formatShortMonthDay(at);
  return at.year == now.year ? short : '$short ${at.year}';
}

String chatDay(BuildContext context, DateTime at, DateTime now) =>
    daysSince(at, now) <= 0
    ? context.words.aiGroupToday
    : chatTime(context, at, now);

String bookLine(BuildContext context, List<ChatVolume> books) =>
    switch (books) {
      [] => '',
      [final one] => one.title,
      [final one, final two] => '${one.title}, ${two.title}',
      [final one, ...final more] => context.words.aiChatsAndMore(
        one.title,
        more.length,
      ),
    };

bool largeWords(BuildContext context) =>
    MediaQuery.textScalerOf(context).scale(17) > 22;
