import '../data/alerts/device.dart';
import 'i18n/language.dart';

ReminderWords reminderWords() {
  final w = shownWords;
  return (
    title: w.appReminderTitle,
    waiting: w.appReminderLibrary,
    resume: w.appReminderBook,
  );
}
