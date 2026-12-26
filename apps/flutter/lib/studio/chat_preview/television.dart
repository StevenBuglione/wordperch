import 'package:material_ui/material_ui.dart';

import '../../reader/couch/talk.dart';
import 'frame.dart';
import 'server.dart';
import 'thinking/scripts.dart';

class PreviewScreen extends StatelessWidget {
  const PreviewScreen({required this.look, required this.child, super.key});
  final PreviewLook look;
  final Widget child;

  @override
  Widget build(BuildContext context) => Directionality(
    textDirection: TextDirection.ltr,
    child: ListenableBuilder(
      listenable: look,
      child: child,
      builder: (context, app) {
        final view = MediaQuery.of(context);
        final size = Size(look.width, look.height);
        return ColoredBox(
          color: const Color(0xff050506),
          child: Center(
            child: FittedBox(
              child: SizedBox.fromSize(
                size: size,
                child: MediaQuery(
                  data: view.copyWith(
                    size: size,
                    padding: EdgeInsets.zero,
                    viewPadding: EdgeInsets.zero,
                    disableAnimations: look.still || view.disableAnimations,
                    textScaler: TextScaler.linear(look.scale),
                  ),
                  child: app!,
                ),
              ),
            ),
          ),
        );
      },
    ),
  );
}

Future<void> thinkOnTelevision(
  CouchTalkState? Function() page,
  ChatPreviewState server,
  String name,
) async {
  final [script, ...rest] = name.replaceFirst('think-', '').split(':');
  final chosen = thinkingScripts[script];
  if (chosen == null) return;
  for (var i = 0; i < 100 && page()?.chat.models == null; i++) {
    await Future<void>.delayed(const Duration(milliseconds: 50));
  }
  final talk = page();
  if (talk == null) return;
  if (talk.chat.responding) await talk.chat.stop();
  server.replay = ThinkingReplay(
    chosen,
    until: rest.isEmpty ? null : int.tryParse(rest.first),
  );
  talk.ask(chosen.question);
}
