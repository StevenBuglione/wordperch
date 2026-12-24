import 'dart:async';
import 'dart:js_interop';

import 'package:material_ui/material_ui.dart';

import 'data/biometrics.dart';
import 'data/device_storage.dart';
import 'data/reading_settings.dart';
import 'domain/personalization.dart';
import 'reader/admin/plugins.dart' show pickPluginPackage;
import 'reader/application.dart';
import 'reader/device_style.dart';
import 'reader/voice/talk.dart';
import 'speech/dictation.dart';
import 'speech/music_output.dart';
import 'speech/speaker.dart';
import 'studio/catalog.dart';
import 'studio/chat_preview/status.dart';
import 'studio/components.dart';
import 'studio/driver.dart';
import 'studio/library.dart';
import 'studio/music/output.dart';
import 'studio/music/replies.dart';
import 'studio/music/steps.dart';
import 'studio/sample_devices.dart';
import 'studio/sample_plugins.dart';
import 'studio/server/proposal.dart';
import 'studio/speech.dart';
import 'studio/symbol_review.dart';
import 'studio/voice.dart';
import 'ui/adaptive.dart';
import 'ui/clock_ink.dart';
import 'ui/steady_semantics.dart';

@JS('wpStudio')
external set _drive(JSFunction callback);

Future<void> main() => runZoned(
  _start,
  zoneValues: {
    pickPluginPackage: SamplePlugins.pick,
    Speaker: SampleNarrator.new,
    Dictation: SampleDictation.new,
    MusicOutput: SampleOutput.new,
    if (Uri.base.queryParameters case {
      'state': 'newOwner' || 'appointed',
      'face': 'off',
    })
      Biometrics: const NoBiometrics()
    else if (const {
      'newOwner',
      'appointed',
    }.contains(Uri.base.queryParameters['state']))
      Biometrics: SampleFace()
    else if (Uri.base.queryParameters['state'] == 'facePhone')
      Biometrics: SampleFace(known: 'k' * 43),
  },
);

Future<void> _start() async {
  final query = Uri.base.queryParameters;
  final scene = query['scene'] ?? 'home';
  final storage = DeviceStorage({
    'welcomed': '1',
    'ui.language': 'en',
    if (query['material'] == 'solid') 'a11y.solid': 'on',
    if (scene == 'focus') 'reader.way': scene,
    if (scene == 'controls' &&
        preset(query['display']).wide &&
        !preset(query['display']).couch)
      'reader.layout': 'pages',
    if (scene.startsWith('listen')) 'reader.way': 'listen',
    if (scene == 'pdf') 'reader.pdfView.test': 'original',
    if (query['theme'] == 'paper') 'mode': 'PAPER',
    'reader.theme': ?query['page'],
    'reader.layout': ?query['layout'],
    if (query['progress'] == 'on')
      Personalization.key: Personalization.defaults
          .change('playerProgress', true)
          .stored,
    if (query['theme'] == 'contrast') 'mode': 'CONTRAST',
  });
  await storage.isolate(() async {
    SteadyBinding.ensureInitialized();
    final style = DeviceStyle(await ReadingSettings.open(null));
    final active = ValueNotifier(preset(query['display']));
    final canvas = GlobalKey();
    final library = StudioLibrary(
      query['state'] ?? 'standard',
      focusPractice: scene == 'focus' && active.value.mobile,
      signedOut: scene == 'signin',
      music: musicScenes.contains(scene)
          ? SampleMusic(
              step: query['step'],
              owner: scene == 'musicFolders' || query['step'] == 'emptyOwner',
            )
          : null,
      paired: scene == 'devices' && query['state'] != 'empty',
      layout: switch (scene) {
        'pdf' || 'comic' => scene,
        'scan' => 'pdf-scan',
        _ => null,
      },
    );
    final driver = Driver(
      canvas,
      () => active.value.name,
      (id) => active.value = preset(id),
    );
    final proposal = query['server'];
    final child = proposal != null
        ? ServerProposal(
            proposal,
            moment: query['moment'] ?? 'day',
            paper: query['theme'] == 'paper',
          )
        : scene == 'components'
        ? Components(style)
        : scene == 'symbols'
        ? SymbolReview(style, step: query['step'])
        : ReaderApplication(
            library.open(tv: active.value.couch),
            style: style,
            startPath: (scenes[scene] ?? scenes['home']!).$3,
            navigate: (_) {},
          );
    runApp(
      ValueListenableBuilder(
        valueListenable: active,
        child: VoiceScope(
          sampleConversation,
          audio: SampleAudio.new,
          child: child,
        ),
        builder: (context, display, app) {
          final insets = display.couch && scene != 'components'
              ? EdgeInsets.zero
              : EdgeInsets.fromLTRB(
                  display.side,
                  display.top,
                  display.side,
                  display.bottom,
                );
          return RepaintBoundary(
            key: canvas,
            child: MediaQuery(
              data: MediaQuery.of(context).copyWith(
                disableAnimations: query['motion'] == 'reduced',
                padding: insets,
                viewPadding: insets,
                textScaler: TextScaler.linear(
                  double.tryParse(query['scale'] ?? '')?.clamp(1, 2) ?? 1,
                ),
              ),
              child: DisplayScope(
                display.couch,
                phoneScreen: display.mobile,
                tabletScreen: display.tabletTools,
                child: display.mobile && query['clock'] == 'on'
                    ? _WithClock(app!, paper: query['theme'] == 'paper')
                    : app!,
              ),
            ),
          );
        },
      ),
    );
    await WidgetsBinding.instance.endOfFrame;
    String? issue;
    final accountMenu = scene == 'profile' || scene == 'quick';
    if (query['state'] == null ||
        query['state'] == 'standard' ||
        accountMenu && query['state'] != 'loading') {
      try {
        await driver.prepare(scene);
        if (canvas.currentContext case final Element root
            when musicScenes.contains(scene) && root.mounted) {
          await showMusic(root, scene, query['step']);
        }
      } on Object catch (error) {
        issue = error.toString();
      }
    }
    Future<JSString> drive(JSString command) async {
      if (issue != null) return 'Failed: $issue'.toJS;
      try {
        return (await driver.handle(command.toDart)).toJS;
      } on Object catch (error) {
        return 'Failed: $error'.toJS;
      }
    }

    final commandHandler = Zone.current.bindUnaryCallback(drive);
    _drive = ((JSString command) => commandHandler(command).toJS).toJS;
  });
}

class _WithClock extends StatefulWidget {
  const _WithClock(this.app, {required this.paper});
  final Widget app;
  final bool paper;

  @override
  State<_WithClock> createState() => _WithClockState();
}

class _WithClockState extends State<_WithClock> {
  final ink = ValueNotifier(Brightness.light);

  @override
  void dispose() {
    ink.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Directionality(
    textDirection: TextDirection.ltr,
    child: Stack(
      fit: StackFit.expand,
      children: [
        ClockInk(
          resting: widget.paper ? Brightness.dark : Brightness.light,
          show: (next) => ink.value = next,
          child: widget.app,
        ),
        PreviewStatus(ink),
      ],
    ),
  );
}
