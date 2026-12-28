import '../speech/online.dart';
import 'i18n/language.dart';

Worded whySilent(OnlineAnswer? answer) => switch (answer) {
  OnlineAnswer.no => (w) => w.onlineDeclined,
  OnlineAnswer.private => (w) => w.onlinePrivateNote,
  _ => (w) => w.readerNoVoice,
};
