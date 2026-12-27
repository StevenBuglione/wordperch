import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/reader_sheet.dart';
import '../components.dart';
import '../sound_room.dart';
import 'route.dart';

Future<void> openSettingsMenu(
  BuildContext context,
  Widget page,
  ReaderLocation location,
) {
  if (!displayOf(context).mobile) {
    return showPage<void>(context, page, location: location);
  }
  return showReaderSheet<void>(
    context: context,
    routeSettings: RouteSettings(arguments: location),
    backgroundColor: Colors.transparent,
    constraints: const BoxConstraints(),
    timing: SheetMotion.form,
    builder: (context) => settingsBounds(SoundRoom(page)),
  );
}
