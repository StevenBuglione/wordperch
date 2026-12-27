import '../api.dart';

enum AlertRoute { push, relay, browser }

typedef ReminderWords = ({
  String title,
  String waiting,
  String Function(String book) resume,
});

abstract interface class AlertDevice {
  String get form;
  String get name;
  AlertRoute get route;
  bool get localReminders;
  bool get background;
  int get slackSeconds;
  Future<bool> allow();
  Future<void> show(String tag, String title, String body);
  Future<void> reminders(List<int> times, String title, String body);
  Future<Json?> subscribe(Json config);
  Future<void> unsubscribe();
  Future<void> watch(bool enabled);
}
