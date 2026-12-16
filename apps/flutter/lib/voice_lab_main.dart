import 'package:flutter/material.dart';
import 'reader_main.dart' as reader;
import 'reader/intelligence/accounts.dart';
import 'voice_lab/bridge.dart';
import 'voice_lab/panel.dart';

Future<void> main() async {
  final bridge = checkedBridge();
  WidgetsFlutterBinding.ensureInitialized().ensureSemantics();
  await reader.startReader(
    wrap: (app) => AccountPreview(
      buildPanel: (session) =>
          VoicePanel(bridge, session, key: ObjectKey(session)),
      child: app,
    ),
  );
}
