import 'package:material_ui/material_ui.dart';

import '../../data/watching.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'words.dart';

class SilentFilm {
  String? _said;

  void look(BuildContext context, Watching watching) {
    final work = watching.card?.work;
    if (!watching.silent || !watching.playing) return;
    if (work == null || work == _said) return;
    if (watching.about == null && !watching.trailer) return;
    _said = work;
    toast(context, filmSilent(context.words, watching.file));
  }
}
