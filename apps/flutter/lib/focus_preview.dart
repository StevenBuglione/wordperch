import 'dart:async';
import 'dart:js_interop';

import 'package:material_ui/material_ui.dart';

import 'data/device_storage.dart';
import 'data/reading_settings.dart';
import 'domain/focus_design.dart';
import 'reader/application.dart';
import 'reader/device_style.dart';
import 'reader/focus/frame.dart';
import 'studio/chat_preview/frame.dart';
import 'studio/library.dart';
import 'studio/sample_novel.dart';
import 'ui/steady_semantics.dart';

@JS('wpPreview')
external set _drive(JSFunction command);

typedef FocusScene = ({
  String title,
  int chapter,
  String from,
  int untouched,
  bool plays,
});

const _scenes = <String, FocusScene>{
  'next': (
    title: 'End of a chapter',
    chapter: 1,
    from: 'She closed the door',
    untouched: 0,
    plays: true,
  ),
  'long': (
    title: 'A long chapter name',
    chapter: 0,
    from: 'The path ended',
    untouched: 0,
    plays: true,
  ),
  'short': (
    title: 'A one-word chapter',
    chapter: 4,
    from: 'The water rose',
    untouched: 0,
    plays: true,
  ),
  'rest': (
    title: 'After a long stretch',
    chapter: 6,
    from: 'They were never',
    untouched: 3,
    plays: true,
  ),
  'end': (
    title: 'End of the book',
    chapter: 8,
    from: 'and this time',
    untouched: 0,
    plays: true,
  ),
  'pause': (
    title: 'Pause and carry on',
    chapter: 2,
    from: 'When the next wave',
    untouched: 0,
    plays: true,
  ),
};

Future<void> main() async {
  final query = Uri.base.queryParameters;
  final storage = DeviceStorage({
    'welcomed': '1',
    'ui.language': query['language'] ?? 'en',
  });
  await storage.isolate(() async {
    SteadyBinding.ensureInitialized();
    final style = DeviceStyle(await ReadingSettings.open(null));
    final look = PreviewLook(
      width: double.tryParse(query['w'] ?? '') ?? 402,
      height: double.tryParse(query['h'] ?? '') ?? 874,
      scale: double.tryParse(query['scale'] ?? '') ?? 1,
      still: query['motion'] == 'reduced',
    );
    final stage = ValueNotifier((name: query['scene'] ?? 'next', turn: 0));
    final app = GlobalKey();
    void show(String name) =>
        stage.value = (name: name, turn: stage.value.turn + 1);
    FocusFrame? frame() {
      FocusFrame? found;
      void visit(Element element) {
        if (found != null) return;
        if (element.widget case final FocusFrame widget) {
          found = widget;
          return;
        }
        element.visitChildren(visit);
      }

      app.currentContext?.visitChildElements(visit);
      return found;
    }

    Future<void> open(int turn) async {
      final scene = _scenes[stage.value.name] ?? _scenes['next']!;
      for (var wait = 0; wait < 80; wait++) {
        await Future<void>.delayed(const Duration(milliseconds: 100));
        if (stage.value.turn != turn) return;
        final shown = frame();
        if (shown == null) continue;
        final r = shown.r;
        if (query['paper'] case final name?) {
          final profile = shown.session.focusProfile;
          if (!profile.loaded) continue;
          profile.collection.select(FocusPreset.values.byName(name).index);
        }
        for (var i = 0; i < scene.untouched; i++) {
          r.stretch.finishedChapter();
        }
        await Future<void>.delayed(const Duration(milliseconds: 900));
        if (stage.value.turn != turn) return;
        if (scene.plays) r.start();
        return;
      }
    }

    Widget reader(int turn) {
      final scene = _scenes[stage.value.name] ?? _scenes['next']!;
      final library = StudioLibrary(
        'standard',
        novel: SampleNovel(place: SampleNovel.near(scene.chapter, scene.from)),
      );
      WidgetsBinding.instance.addPostFrameCallback(
        (_) => unawaited(open(turn)),
      );
      return ReaderApplication(
        library.open(tv: false),
        key: app,
        style: style,
        startPath: const ['reader', 'test'],
        navigate: (_) {},
      );
    }

    style.change((s) => s.chooseWay(ReadingWay.focus));
    runApp(
      PreviewFrame(
        look: look,
        bare: query.containsKey('frame'),
        style: style,
        paper: () => const {'paper', 'sepia'}.contains(query['paper']),
        steps: [
          for (final entry in _scenes.entries)
            (title: entry.value.title, run: () => show(entry.key)),
          (
            title: 'Text size',
            run: () => look.change(scale: look.scale == 1 ? 1.5 : 1),
          ),
          (
            title: 'Smaller phone',
            run: () => look.change(
              width: look.width == 402 ? 375 : 402,
              height: look.width == 402 ? 667 : 874,
            ),
          ),
          (title: 'Reduced motion', run: () => look.change(still: !look.still)),
        ],
        child: ValueListenableBuilder(
          valueListenable: stage,
          builder: (_, now, _) =>
              KeyedSubtree(key: ValueKey(now.turn), child: reader(now.turn)),
        ),
      ),
    );
    _drive = ((JSString name) => show(name.toDart)).toJS;
  });
}
