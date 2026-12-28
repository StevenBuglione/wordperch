import 'dart:convert';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/chat_answer.dart';
import '../domain/study_shortcuts.dart';
import '../domain/text_anchor.dart';
import '../reader/annotation_editor.dart';
import '../reader/answers/answer.dart';
import '../reader/book_material.dart';
import '../reader/chat/chat_words.dart';
import '../reader/chat/composer.dart';
import '../reader/chat/message.dart';
import '../reader/chat/phone_passage.dart';
import '../reader/collection_page.dart';
import '../reader/composer/hub.dart';
import '../reader/corners/middles.dart';
import '../reader/focus/pace_ruler.dart';
import '../reader/focus/pace_scale.dart';
import '../reader/focus/speed.dart';
import '../reader/focus/stage.dart';
import '../reader/front/author_page.dart';
import '../reader/front/home_page.dart';
import '../reader/front/series_page.dart';
import '../reader/i18n/language.dart';
import '../reader/listen_view.dart';
import '../reader/listening_dock.dart';
import '../reader/live/stage.dart';
import '../reader/mini_player.dart';
import '../reader/note_list.dart';
import '../reader/notes/detail.dart';
import '../reader/page_body.dart';
import '../reader/page_controls.dart';
import '../reader/phone_print_frame.dart';
import '../reader/player_pull.dart';
import '../reader/printed_reader.dart';
import '../reader/resume_strip.dart';
import '../reader/server/settings_list.dart';
import '../reader/settings/phone_rows.dart';
import '../reader/settings/phone_switch.dart';
import '../reader/shelves.dart';
import '../reader/study/phone_moment.dart';
import '../reader/tv_page.dart';
import '../reader/voice/phone_talk.dart';
import '../ui/editor/manuscript_view.dart';
import '../ui/motion.dart';
import '../ui/phone_composer.dart';
import 'appearance_review.dart';
import 'book_review.dart';
import 'catalog.dart';
import 'chapter_journey.dart';
import 'dock_pull.dart';
import 'frame_samples.dart';
import 'owner_review.dart';
import 'question_review.dart';
import 'settings_review.dart';
import 'study_review.dart';
import 'tablet_review.dart';
import 'voice_review.dart';
import 'writing_review.dart';

class Driver {
  Driver(this.canvas, this.display, this.resize);
  final GlobalKey canvas;
  FrameSamples? _recording;
  final String Function() display;
  final ValueChanged<String> resize;

  bool get _panelTours => reviewLayouts.containsKey(display());
  bool get _readerTours => preset(display()).mobile || _panelTours;

  Iterable<Element> _tree() sync* {
    final elements = <Element>[];
    void visit(Element node) {
      if (node.widget case TickerMode(enabled: false)) return;
      if (node.widget case Offstage(offstage: true)) return;
      if (node.widget case Visibility(visible: false)) return;
      if (node.widget case FadeTransition(
        :final opacity,
        alwaysIncludeSemantics: true,
      ) when opacity.isDismissed) {
        return;
      }
      elements.add(node);
      if (node case MultiChildRenderObjectElement(
        renderObject: RenderIndexedStack(:final index),
      )) {
        var i = 0;
        node.visitChildElements((child) {
          if (i++ == index) visit(child);
        });
        return;
      }
      node.visitChildElements(visit);
    }

    canvas.currentContext?.visitChildElements(visit);
    yield* elements.reversed;
  }

  bool _onPhoneHome(Element e) =>
      e.findAncestorWidgetOfExactType<FrontHome>() != null;

  Map<String, Element> get controls {
    final found = <String, Element>{};
    for (final e in _tree()) {
      final w = e.widget;
      if (w is Semantics &&
          w.properties.onTap != null &&
          w.properties.label != null) {
        final label = w.properties.label!;
        found.putIfAbsent(label, () => e);
        final part = switch (label) {
          _ when label.startsWith('Choose a model, ') => '@model',
          _
              when label.startsWith('Cited passage, ') ||
                  label.startsWith('Sources, ') =>
            '@cited',
          'Resume' when _onPhoneHome(e) => 'Continue reading',
          'The River Gate' when _onPhoneHome(e) => 'Details',
          _ when label.startsWith('The River Gate, Mae Linden') =>
            'The River Gate',
          _ when label.startsWith('Mae Linden, ') => 'Mae Linden',
          _ when label.startsWith('All highlights and notes. ') =>
            '@olderNotes',
          _ when label.split(', ').first == 'The crossing' => 'Chapter 1',
          _ when label.startsWith('The missing bridge ') =>
            'The missing bridge The River Gate',
          'The River Gate, journal' => '@journal',
          _ when label.startsWith('Why Mara trusts the map. ') => '@notePage',
          _ when label.startsWith('Everything about tides. ') => '@longPage',
          _ when label.startsWith('The missing bridge, ') => '@bridgeChat',
          _ when label.startsWith('Quiz me on ') => '@quizStarter',
          _ when label == 'Choose a book' || label.endsWith(', Another book') =>
            '@book',
          _ => null,
        };
        if (part != null) found.putIfAbsent(part, () => e);
        if (e.findAncestorWidgetOfExactType<PhoneQuestionBar>() != null &&
            w.child is Tooltip) {
          found['@restoreQuestion'] = e;
        }
        if (e.findAncestorWidgetOfExactType<BookNotes>() != null) {
          found['@bookNote'] = e;
        }
      }
      if (w is CollectionPage) found['@${w.type.name}'] = e;
      if (w is AuthorFace) found['@author'] = e;
      if (w is SeriesFace) found['@series'] = e;
      if (w is PhoneSwitch &&
          e.findAncestorWidgetOfExactType<PhoneToggle>()?.title ==
              'Reduce transparency') {
        found['@accessSwitch'] = e;
      }
      if (w is PhoneRow && w.onTap != null) {
        found['row:${w.title}'] = e;
      }
      if (w is SettingsLine && w.open != null) found['row:${w.title}'] = e;
      if (w is Text && w.data != null) {
        found.putIfAbsent('text:${w.data}', () => e);
      }
      if (w is RawImage && w.image != null) found['@art'] = e;
      if (w is PhoneTalk) {
        found['@voicePanel'] = e;
        if (w.talk.simulated) found['@simulatedVoice'] = e;
        if (w.talk.canType) found['@voiceTurn${w.talk.lines.length}'] = e;
      }
      if (w is ChatRoute) found['@bookChat'] = e;
      if (w is PageControls && w.expanded) found['@bars'] = e;
      if (w is LiveStage) found['@call'] = e;
      if (w is AnnotationEditor) found['@annotation'] = e;
      if (w is ManuscriptView) found['@manuscript'] = e;
      if (w is NoteList) found['@notebook'] = e;
      if (w is NoteDetail) found['@detail'] = e;
      if (w is PrintedReader) found['@print'] = e;
      if (w is PhonePrintFrame) {
        found[w.controller.bars ? '@printTools' : '@printQuiet'] = e;
        found['@printPage${w.controller.page + 1}'] = e;
      }
      if (w is PageBody) {
        found['@page'] = e;
        if (w.reader.citedRange != null) found['@citation'] = e;
      }
      if (w is TvPage) found['@remote'] = e;
      if (w is ListenView) {
        found['@listen'] = e;
        found[w.reader.narrating?.call() == true ? '@speaking' : '@silent'] = e;
      }
      if (w is MiniPlayer) found['@mini'] = e;
      if (w is PhoneMoment) found['@moment${w.playback.cursor + 1}'] = e;
      if (w is ChatModel || w is ComposerChoice) found['@model'] = e;
      if (w is IconButton &&
          w.tooltip != null &&
          (e.findAncestorWidgetOfExactType<PhoneAskHeader>() != null ||
              e.findAncestorWidgetOfExactType<PhoneMoment>() != null)) {
        found[w.tooltip!] = e;
      }
      final answer = switch (w) {
        ClearAnswer(:final message) || AssistantTurn(:final message) => message,
        _ => null,
      };
      if (answer != null) {
        found['answer:${bodyText(answer).split('\n').first}'] = e;
      }
      if (w is ChatComposer) found['@questionComposer'] = e;
      if (w is ChatComposer && w.controller.draft.text == followUpDraft) {
        found['@questionDraft'] = e;
      }
      if (w is EditableText) {
        found['@input'] = e;
        if (e.findAncestorWidgetOfExactType<AnnotationEditor>() != null) {
          found['@annotationInput'] = e;
        }
      }
      if (w is ResumeStrip) found['@nowReading'] = e;
      if (w is FocusSpeed || w is FocusPaceCapsule) found['@speed'] = e;
      if (w is PaceRuler) found['@ruler'] = e;
      if (w is PaceScale) found['@paceScale'] = e;
      if (w is FocusStage) {
        found['@focus'] = e;
        found[w.r.playing ? '@playing' : '@paused'] = e;
        if (!w.r.playing && preset(display()).mobile) {
          found.putIfAbsent('Play', () => e);
        }
      }
    }
    return found;
  }

  bool get _cornered {
    final all = controls;
    return all.containsKey('@listen') &&
        all.containsKey('Close book') &&
        !all.containsKey('Minimize');
  }

  Future<Element> _wait(String name) async {
    for (int i = 0; i < 42; i++) {
      final all = controls;
      for (final label in name.split('|')) {
        final e = all[label];
        if (e != null) return e;
      }
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    final shown = controls.keys.where((key) => !key.startsWith('text:'));
    throw StateError(
      'Could not find $name on ${display()} among ${shown.join('; ')}',
    );
  }

  Future<void> _tap(String label) async {
    if (const {
      'Display',
      'Themes & Settings',
      'X-Ray',
      'Talk',
      'Contents',
      'Ask',
    }.contains(label)) {
      final hidden = !controls.containsKey(label);
      if (hidden &&
          preset(display()).mobile &&
          controls.containsKey('@page') &&
          !controls.containsKey('More')) {
        await perform('@center', 'More');
      }
      if (hidden && controls.containsKey('More')) {
        await _tap('More');
        await _wait(label);
        await Future<void>.delayed(const Duration(milliseconds: 360));
      }
    }
    for (var attempt = 0; attempt < 12; attempt++) {
      final point = await _reach(label, clear: attempt > 2);
      if (point != null) return _tapPoint(point);
      await Future<void>.delayed(const Duration(milliseconds: 80));
    }
    throw StateError('Control is covered or outside the viewport');
  }

  Future<Offset?> _reach(String label, {required bool clear}) async {
    late Element element;
    for (var frame = 0; frame < 4; frame++) {
      element = await _wait(label);
      await Scrollable.ensureVisible(
        element,
        alignment: clear ? .5 : 0,
        alignmentPolicy: clear
            ? ScrollPositionAlignmentPolicy.explicit
            : ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
      );
      await WidgetsBinding.instance.endOfFrame;
      if (element.mounted) break;
    }
    if (!element.mounted) throw StateError('Control moved');
    final render = element.findRenderObject()! as RenderBox;
    final point = render.localToGlobal(render.size.center(Offset.zero));
    final hit = HitTestResult();
    final binding = WidgetsBinding.instance;
    binding.hitTestInView(hit, point, View.of(element).viewId);
    return hit.path.any((entry) => entry.target == render) ? point : null;
  }

  Future<void> _scrollTo(String name) async {
    await _settled();
    for (var i = 0; i < 24 && !controls.containsKey(name); i++) {
      final view = _tree()
          .whereType<StatefulElement>()
          .map((element) => element.state)
          .whereType<ScrollableState>()
          .map((state) => state.position)
          .where((at) => at.axis == Axis.vertical && at.extentAfter > 0)
          .lastOrNull;
      if (view == null) return;
      view.jumpTo(math.min(view.pixels + 300, view.maxScrollExtent));
      await WidgetsBinding.instance.endOfFrame;
    }
  }

  bool get _asking => controls.containsKey('@questionComposer');

  Future<void> _write(String words) async {
    final draft = TextEditingValue(
      text: words,
      selection: TextSelection.collapsed(offset: words.length),
    );
    if (controls['@questionComposer']?.widget
        case final ChatComposer composer) {
      composer.controller.draft.value = draft;
    } else {
      final input = await _wait('@input');
      ((input as StatefulElement).state as EditableTextState)
          .updateEditingValue(draft);
    }
    await WidgetsBinding.instance.endOfFrame;
  }

  Future<void> _say(String words) async {
    await _write(words);
    await _tap('Send');
  }

  Future<void> _settled() =>
      Future<void>.delayed(const Duration(milliseconds: 520));

  Future<void> _tapPoint(Offset point) async {
    final binding = WidgetsBinding.instance;
    binding.handlePointerEvent(PointerDownEvent(pointer: 42, position: point));
    await Future<void>.delayed(const Duration(milliseconds: 65));
    _recording?.begin();
    binding.handlePointerEvent(PointerUpEvent(pointer: 42, position: point));
  }

  Future<void> drag(
    Offset from,
    double delta, {
    bool settle = false,
    bool horizontal = false,
    int moves = 14,
  }) async {
    _recording?.begin();
    final binding = WidgetsBinding.instance;
    var point = from;
    binding.handlePointerEvent(PointerDownEvent(pointer: 43, position: from));
    for (var i = 1; i <= moves; i++) {
      final t = i / moves;
      final next =
          from +
          (horizontal ? Offset(delta, 0) : Offset(0, delta)) *
              (settle ? Curves.easeInOutCubic.transform(t) : t);
      final diff = next - point;
      point = next;
      binding.handlePointerEvent(
        PointerMoveEvent(
          pointer: 43,
          position: point,
          delta: diff,
          timeStamp: Duration(milliseconds: i * 22),
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 22));
    }
    if (settle) await Future<void>.delayed(const Duration(milliseconds: 110));
    binding.handlePointerEvent(
      PointerUpEvent(
        pointer: 43,
        position: point,
        timeStamp: const Duration(milliseconds: 440),
      ),
    );
  }

  Future<void> step(String name, int index) async {
    if (display() == 'tv' && privateJourneys.contains(name)) {
      throw StateError('Choose a personal display to edit notes.');
    }
    final (_, action, expect) = journeys[name]![index];
    if (preset(display()).mobile && privateJourneys.contains(name)) {
      final (own, then) = phonePassageNote[index] ?? (action, expect);
      return perform(own, then);
    }
    await perform(action, expect);
  }

  static const _picked =
      'Only the river had changed. It was wider now, and the little bridge had gone.';

  Future<(PageBody, ReadRange)> _selection() async {
    final body = (await _wait('@page')).widget as PageBody;
    final at = body.reader.text.indexOf(_picked);
    if (at < 0) throw StateError('Missing passage');
    _recording?.begin();
    return (body, (start: at, end: at + _picked.length));
  }

  Future<void> explainSelection() async {
    final (body, range) = await _selection();
    if (body.ask == null) throw StateError('Missing passage');
    body.ask!(_picked, true, range);
  }

  Future<void> noteSelection() async {
    final (body, range) = await _selection();
    body.note(range);
  }

  Future<void> _guideReady() async {
    final close = await _wait('Close X-Ray');
    final route = ModalRoute.of(close);
    while (route != null &&
        route.isCurrent &&
        route.animation?.isCompleted == false) {
      await WidgetsBinding.instance.endOfFrame;
    }
    if (!close.mounted || route?.isCurrent != true) {
      throw StateError('Listening guide left the screen');
    }
    await WidgetsBinding.instance.endOfFrame;
  }

  Future<void> _openOlderNotesFor(String action) async {
    await _wait('@olderNotes|$action');
    if (controls.containsKey('@olderNotes')) await _olderNotes();
  }

  Future<void> _olderNotes() async {
    await _wait('@olderNotes');
    await _settled();
    await _tap('@olderNotes');
    await _wait('@notebook');
    await _settled();
  }

  Future<void> prepare(String scene) async {
    final tv = display() == 'tv';
    if (scene == 'profile' || scene == 'quick') {
      await _wait('Account');
      await Future<void>.delayed(const Duration(milliseconds: 530));
      if (preset(display()).mobile) {
        return perform('Account', 'row:Theme & text');
      }
      await perform('Account', 'Quick settings');
      if (scene == 'quick') await perform('Quick settings', 'text:Reading');
      return;
    }
    if (const {'selection', 'source', 'passageDraft'}.contains(scene)) {
      if (tv) return;
      await _wait('@page');
      await Future<void>.delayed(const Duration(milliseconds: 500));
      if (preset(display()).mobile) {
        await (scene == 'passageDraft' ? noteSelection() : explainSelection());
        await _wait(scene == 'passageDraft' ? '@annotation' : '@bookChat');
        return;
      }
      await explainSelection();
      await _wait('Selected passage');
      await Future<void>.delayed(const Duration(milliseconds: 640));
      if (scene != 'selection') await perform('Selected passage', 'Add note');
      if (scene == 'passageDraft') await _tap('Add note');
      return;
    }
    if (scene == 'talk' && tv) return;
    if (scene.startsWith('listen') && scene != 'listen') {
      await _wait('@listen');
      await Future<void>.delayed(const Duration(milliseconds: 560));
      if (scene == 'listenChapters') {
        await _tap('Contents');
        return;
      }
      if (tv && scene == 'listenXray') {
        await _tap('X-Ray');
        return;
      }
      await perform('More', 'Sleep timer');
      final name = const {
        'listenVoice': 'Voice',
        'listenSleep': 'Sleep timer',
        'listenXray': 'X-Ray',
      }[scene];
      if (name != null) await _tap(name);
      if (scene == 'listenXray' && _readerTours) {
        await _guideReady();
      }
      return;
    }
    if (const {'recapStory', 'quiz', 'quizReview'}.contains(scene)) {
      await _wait('@model');
      await Future<void>.delayed(const Duration(milliseconds: 660));
      if (scene == 'recapStory') {
        return perform('@catchUp', '@cited|text:The River Gate · Chapter 1');
      }
      await perform('@quizMe', 'answer:First question.');
      if (scene == 'quizReview') {
        await perform('@quizReply', 'answer:That’s right.');
      }
      return;
    }
    if (scene == 'models' || scene == 'picker') {
      await _wait('@model');
      await Future<void>.delayed(const Duration(milliseconds: 660));
      await _tap(scene == 'picker' ? '@book' : '@model');
      return;
    }
    if (scene == 'account' || scene.startsWith('connect')) {
      final service = scene == 'connectKey'
          ? 'text:OpenRouter'
          : 'text:ChatGPT';
      if (preset(display()).mobile) {
        await _wait('row:AI accounts');
        await Future<void>.delayed(const Duration(milliseconds: 510));
        await _tap('row:AI accounts');
      }
      await _wait(service);
      await Future<void>.delayed(const Duration(milliseconds: 510));
      await _tap(service);
      if (scene != 'account') {
        if (display() == 'tv' && scene == 'connectKey') return;
        const connect =
            'text:Connect|text:Sign in|text:Add key|text:Scan to sign in';
        await _wait(connect);
        await Future<void>.delayed(const Duration(milliseconds: 510));
        await _tap(connect);
      }
      return;
    }
    if (const {'journal', 'notePage', 'notePageLong'}.contains(scene)) {
      if (!preset(display()).mobile) return;
      await _wait('@journal');
      await _settled();
      if (scene == 'notePageLong') {
        final size = MediaQuery.sizeOf(canvas.currentContext!);
        for (var i = 0; i < 6 && !controls.containsKey('@longPage'); i++) {
          await drag(Offset(size.width / 2, size.height * .66), -420);
          await _settled();
        }
        return _tap('@longPage');
      }
      await _tap('@journal');
      if (scene == 'journal') return;
      await _wait('@notePage');
      await _settled();
      return _tap('@notePage');
    }
    if (const {'notesOlder', 'note', 'editor'}.contains(scene) &&
        preset(display()).mobile) {
      await _olderNotes();
    }
    if (scene == 'note' || scene == 'editor') {
      await step('Revisit a note', 1);
      if (scene == 'editor' && !tv) {
        await _tap('Edit note');
        final field = await _wait('@manuscript|@annotationInput');
        final animation = ModalRoute.of(field)?.animation;
        while (animation?.status == AnimationStatus.forward) {
          await WidgetsBinding.instance.endOfFrame;
        }
      }
      return;
    }
    final target = {
      'controls': '',
      'music': '',
      'pageMore': 'More',
      'mode': 'Reading mode',
      'askPane': tv ? 'Ask about this page' : 'Ask',
      'person': 'X-Ray',
      'talk': 'Talk',
      'chapters': 'Contents',
      'display': switch (preset(display())) {
        final shape when shape.mobile && !shape.short => 'Themes & Settings',
        _ => 'Display',
      },
      'xray': 'X-Ray',
    }[scene];
    if (target == null) return;
    await _wait('@page');
    await Future<void>.delayed(const Duration(milliseconds: 520));
    if (_panelTours && scene == 'display') {
      await perform('Themes & Settings', 'Customize');
      return;
    }
    await perform('@center', 'Reading mode');
    if (target.isNotEmpty) {
      await _tap(target);
      await Future<void>.delayed(const Duration(milliseconds: 430));
      if (preset(display()).mobile) {
        if (scene == 'askPane') await _wait('@bookChat');
        if (scene == 'talk') await _wait('@call');
      }
      if (scene == 'person') await _tap('text:Mara');
    }
  }

  Future<void> perform(String action, String expect) async {
    final tv = display() == 'tv';
    if (tv &&
        const {
          '@center',
          '@cancelPull',
          'Reading mode',
          '@library',
        }.contains(action)) {
      _recording?.begin();
    }
    switch (action) {
      case _ when expect == '@notebook' && preset(display()).mobile:
        await _tap(action);
        await _olderNotes();
      case 'Minimize' when _cornered:
        if (await _reach('Close book', clear: false) == null) {
          await _tap('@listen');
          await _settled();
        }
        await _tap('Close book');
      case '@practice':
        final stage = (await _wait('@paused')).widget as FocusStage;
        final at = stage.r.text.indexOf('extraordinary');
        if (at < 0) throw StateError('Open Focus with the phone sample');
        _recording?.begin();
        stage.r.seek(at);
      case '@paceUp' || '@paceDown' when preset(display()).mobile:
        final box = (await _wait('@paused')).findRenderObject()! as RenderBox;
        await drag(
          box.localToGlobal(Offset(box.size.width - 25, box.size.height / 2)),
          action == '@paceUp' ? -32 : 32,
          moves: 4,
        );
      case 'Ahead a sentence' when preset(display()).mobile:
        final box = (await _wait('@paused')).findRenderObject()! as RenderBox;
        await drag(
          box.localToGlobal(box.size.center(Offset.zero)),
          -120,
          horizontal: true,
        );
      case '@rulerSwipe' || '@maxPace':
        final box =
            (await _wait('@paceScale')).findRenderObject()! as RenderBox;
        final span = box.size.width - 48;
        final start = action == '@maxPace' ? .25 : .2;
        final end = action == '@maxPace' ? 1.0 : 1 / 3;
        await drag(
          box.localToGlobal(Offset(24 + span * start, box.size.height / 2)),
          span * (end - start),
          horizontal: true,
        );
      case '@dismissRuler':
        final ruler = await _wait('@ruler');
        final route = ModalRoute.of(ruler)!;
        _recording?.begin();
        if (!await Navigator.maybePop(ruler)) {
          throw StateError('The speed ruler did not dismiss');
        }
        await route.completed.timeout(const Duration(seconds: 5));
      case '@edgeSpeed':
        final box = (await _wait('@playing')).findRenderObject()! as RenderBox;
        await drag(
          box.localToGlobal(Offset(box.size.width - 25, box.size.height * .56)),
          -84,
        );
      case '@paceUp' || '@paceDown':
        await _tap(action == '@paceUp' ? 'Faster|@speed' : 'Slower');
      case '@explain' when !tv:
        await explainSelection();
      case '@catchUp':
        if (tv) {
          await _say(CatchUpAsk.recap.prompt(shownWords));
        } else if (_asking) {
          await _tap('@book');
          await _settled();
          await _tap('Catch me up');
          await _settled();
          await _tap('Send');
        } else {
          await _tap('Catch me up');
        }
      case '@quizMe':
        if (controls.containsKey('@quizStarter')) {
          await _tap('@quizStarter');
        } else {
          await _say("Quiz me: five quick questions on what I've read so far.");
        }
      case '@quizReply':
        await _say('One was for the pilot and one was for the keeper.');
      case '@draftQuestion':
        if (_asking) {
          await _tap('Catch me up');
        } else {
          await _tap('The River Gate');
          await _settled();
          await _write(followUpDraft);
        }
      case '@keepModel' when !_asking:
        await _tap('text:Verse');
      case '@resumeDraft':
        await _tap(_asking ? 'Close' : 'text:New chat');
      case '@followUp' when !tv:
        final composer = await _wait('@questionComposer');
        _recording?.begin();
        final chat = (composer.widget as ChatComposer).controller;
        chat.draft.value = const TextEditingValue(
          text: followUpDraft,
          selection: TextSelection.collapsed(offset: followUpDraft.length),
        );
      case '@stopVoice' when !tv:
        await _tap('Speak');
        await Future<void>.delayed(const Duration(milliseconds: 490));
        await _tap('Stop listening');
      case '@voiceDraft' when !tv:
        final panel = (await _wait('@voicePanel')).widget as PhoneTalk;
        _recording?.begin();
        panel.draft.value = const TextEditingValue(
          text: voiceFollowUp,
          selection: TextSelection.collapsed(offset: voiceFollowUp.length),
        );
      case 'text:Save' when !tv:
        final note = ModalRoute.of(await _wait('@annotation'));
        await _tap(action);
        await note?.completed.timeout(const Duration(seconds: 5));
      case '@revise' when !tv:
      case '@compose' when !tv:
        final thought = action == '@revise'
            ? revisedNote
            : 'What changed at the crossing?\n\nMara trusts the river in front of her more than the old map.';
        final editor = await _wait('@manuscript|@annotationInput');
        _recording?.begin();
        if (editor.widget case final ManuscriptView view) {
          await view.buffer.replacePlain(thought, thought.length);
        } else {
          final field = (editor as StatefulElement).state as EditableTextState;
          field.updateEditingValue(
            TextEditingValue(
              text: thought,
              selection: TextSelection.collapsed(offset: thought.length),
            ),
          );
        }
        FocusManager.instance.primaryFocus?.unfocus();
      case '@query' when tv:
        for (final letter in 'river'.split('')) {
          await _tap('text:$letter');
        }
      case '@query':
      case '@findAuthor':
        if (action == '@query') await _tap('@input');
        final query = switch (action) {
          '@query' => 'river',
          _ => 'Mae',
        };
        final input = await _wait('@input');
        if (!input.mounted) throw StateError('Search field moved');
        final field = (input as StatefulElement).state as EditableTextState;
        _recording?.begin();
        field.updateEditingValue(
          TextEditingValue(
            text: query,
            selection: TextSelection.collapsed(offset: query.length),
          ),
        );
        field.performAction(TextInputAction.search);
        FocusManager.instance.primaryFocus?.unfocus();
      case '@scroll' when tv:
        final shelf = FocusManager.instance.rootScope.traversalDescendants
            .where(
              (n) =>
                  n.context?.findAncestorWidgetOfExactType<BookShelf>() != null,
            )
            .firstOrNull;
        if (shelf == null) throw StateError('No focusable TV shelf');
        _recording?.begin();
        shelf.requestFocus();
        await WidgetsBinding.instance.endOfFrame;
      case '@scrollBook':
      case '@returnBook':
      case '@scrollSeries':
        final row = await _wait(
          action == '@scrollSeries'
              ? 'Book 3, Signal Fire, 3 min left'
              : 'Chapter 1',
        );
        if (!row.mounted) throw StateError('Scroll target moved');
        final page = Scrollable.of(row, axis: Axis.vertical).position;
        final target = action == '@returnBook' ? 0.0 : page.maxScrollExtent;
        if (page.maxScrollExtent < 1) {
          throw StateError('Book details did not have room to scroll');
        }
        _recording?.begin();
        await page.glide(
          target,
          (page.pixels - target).abs() < 1
              ? Duration.zero
              : unlessStill(row, const Duration(milliseconds: 540)),
          along: Curves.easeInOutCubic,
        );
        if ((target - page.pixels).abs() > 1) {
          throw StateError('Book scroll interrupted');
        }
      case '@layoutOptions':
      case '@scroll' when preset(display()).narrow:
        final options = action == '@layoutOptions';
        final heading = await _wait(
          options ? 'row:Use device defaults' : 'text:Also open',
        );
        if (!heading.mounted) throw StateError('Scroll target moved');
        _recording?.begin();
        await Scrollable.ensureVisible(
          heading,
          alignment: options ? .84 : .05,
          duration: MediaQuery.disableAnimationsOf(heading)
              ? Duration.zero
              : const Duration(milliseconds: 380),
          curve: Curves.easeOutCubic,
        );
      case '@scroll':
      case '@cancelPull' when !tv:
        final render = canvas.currentContext!.findRenderObject()! as RenderBox;
        final h = render.size.height;
        final browse = action == '@scroll';
        final settleShelf = browse && display() == 'phone';
        final distance = settleShelf
            ? -.32
            : browse
            ? -.37
            : .115;
        await drag(
          render.localToGlobal(
            Offset(render.size.width * .5, h * (browse ? .57 : .26)),
          ),
          h * distance,
          settle: settleShelf,
        );
      case '@cancelPull':
        final node = FocusManager.instance.primaryFocus;
        if (node == null) throw StateError('Remote focus is missing');
        const event = KeyDownEvent(
          physicalKey: PhysicalKeyboardKey.arrowUp,
          logicalKey: LogicalKeyboardKey.arrowUp,
          timeStamp: Duration.zero,
        );
        for (final target in [node, ...node.ancestors]) {
          if (target.onKeyEvent?.call(target, event) ==
              KeyEventResult.handled) {
            break;
          }
        }
        await WidgetsBinding.instance.endOfFrame;
      case '@library' when tv:
        await Navigator.maybePop(await _wait('@page'));
        await _wait('@notebook');
        await Future<void>.delayed(const Duration(milliseconds: 430));
        await _tap('Library');
      case '@library':
        if (!controls.containsKey('@notebook')) {
          final route = controls['@detail']!;
          await Navigator.maybePop(route);
          await Future<void>.delayed(const Duration(milliseconds: 440));
        }
        await _tap('Library');
      case '@back' || '@keepModel':
        _recording?.begin();
        final route = controls.values.first;
        if (!await Navigator.maybePop(route)) {
          throw StateError('No previous screen');
        }
      case '@center' when display() == 'tv':
        final node = FocusManager.instance.primaryFocus;
        if (node == null) throw StateError('Remote focus is missing');
        const event = KeyDownEvent(
          physicalKey: PhysicalKeyboardKey.enter,
          logicalKey: LogicalKeyboardKey.enter,
          timeStamp: Duration.zero,
        );
        for (final target in [node, ...node.ancestors]) {
          if (target.onKeyEvent?.call(target, event) ==
              KeyEventResult.handled) {
            break;
          }
        }
      case '@center'
          when controls.containsKey('@bars') && controls.containsKey(expect):
        if (_recording != null) {
          await _tap('@focus|@page');
          await _settled();
          await _tap('@focus|@page');
        }
      case '@center':
        await _tap('@focus|@page');
      case '@note' when !tv:
        await noteSelection();
      case '@stay':
        break;
      case '@start':
        await _wait('@art');
      default:
        await _tap(action);
    }
    await Future<void>.delayed(const Duration(milliseconds: 520));
    if (action == '@back' && expect == '@page') {
      for (var i = 0; i < 45 && controls.containsKey('Selected passage'); i++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      if (controls.containsKey('Selected passage')) {
        throw StateError('The passage panel did not close');
      }
    }
    if (expect == '@mini' || action == '@back') {
      for (var i = 0; i < 45 && controls.containsKey('@listen'); i++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      if (controls.containsKey('@listen')) {
        throw StateError('The previous player did not leave the screen');
      }
    }
    await _wait(switch (expect) {
      '@detail' when tv => '@page',
      _ => expect,
    });
  }

  ReaderRoute<Object?>? inspection;
  DockPull? lift;
  void releasePull() {
    lift?.cancel();
    lift = null;
    final route = inspection;
    inspection = null;
    if (route != null && route.isCurrent) route.release(false, () {});
  }

  Future<void> inspect(String phase) async {
    if (phase == '0') {
      final lifted = lift != null;
      releasePull();
      if (lifted) await Future<void>.delayed(const Duration(milliseconds: 265));
      return;
    }
    final targets = controls;
    final element = targets['@listen'];
    final dock = targets['@mini'];
    const phases = {'25': .25, '50': .5, '75': .75};
    if (element == null && dock != null && display() == 'phone') {
      if (lift?.element != dock) releasePull();
      final hold = lift ??= DockPull.start(dock);
      if (phase == 'slow') {
        for (var i = 1; i <= 36 && lift == hold && dock.mounted; i++) {
          hold.move(i / 36);
          await Future<void>.delayed(const Duration(milliseconds: 45));
        }
        if (lift == hold) releasePull();
      } else {
        hold.move(phases[phase] ?? 0);
      }
      await WidgetsBinding.instance.endOfFrame;
      return;
    }
    if (display() == 'tv' || element == null) {
      throw StateError('Open Listen on a touch or pointer display first.');
    }
    final route = ModalRoute.of(element);
    if (route is! ReaderRoute<Object?> || !route.isCurrent || route.reduced) {
      throw StateError('Wait for the player to settle with motion enabled.');
    }
    if (!route.dragging) route.beginPull();
    if (!route.dragging) throw StateError('Wait for the player to settle.');
    inspection = route;
    if (phase == 'slow') {
      for (var i = 0; i <= 36 && inspection == route && route.isCurrent; i++) {
        route.pull(i / 48);
        await Future<void>.delayed(const Duration(milliseconds: 45));
      }
      releasePull();
    } else {
      route.pull(phases[phase] ?? 0);
    }
    await WidgetsBinding.instance.endOfFrame;
  }

  Future<String> handle(String command) async {
    if (command.startsWith('sample/')) {
      if (_recording != null) throw StateError('Capture in progress');
      final samples = FrameSamples(
        canvas,
        afterSheet: command == 'sample/listenGuide/return',
      );
      _recording = samples;
      try {
        final action = command.substring(7);
        if (action == 'release') samples.begin();
        final state = await handle(action);
        return jsonEncode({
          'state': jsonDecode(state),
          'frames': await samples.finish(),
        });
      } finally {
        samples.dispose();
        _recording = null;
      }
    }
    final parts = command.split('/');
    if ((inspection != null || lift != null) &&
        !{'probe', 'snapshot', 'pull'}.contains(parts.first)) {
      final settling = lift == null ? 215 : 265;
      releasePull();
      await Future<void>.delayed(Duration(milliseconds: settling));
    }
    switch (parts.first) {
      case 'accessSwitch':
        final element = await _wait('@accessSwitch');
        final view = Scrollable.maybeOf(element)?.position;
        final before = view?.pixels;
        await Scrollable.ensureVisible(element, alignment: .5);
        if (view?.pixels != before) {
          await WidgetsBinding.instance.endOfFrame;
        }
        final render = element.findRenderObject()! as RenderBox;
        final point = render.localToGlobal(render.size.center(Offset.zero));
        return jsonEncode({
          'x': point.dx,
          'y': point.dy,
          'value': (element.widget as PhoneSwitch).value,
        });
      case 'pull':
        await inspect(parts.last);
      case 'retry':
        await perform('Try again|Retry', 'Continue reading');
      case 'tabletReview':
        if (!_panelTours) throw StateError('Select a tablet or wide browser');
        final sequence =
            reviewLayouts[display()] == 'landscape' && parts[1] == 'library'
            ? landscapeNavigation
            : tabletReview[parts[1]]!;
        final step = sequence.singleWhere((s) => s.$1 == parts.last);
        final panel = parts[1] == 'library' ? controls['Close'] : null;
        final route = panel == null ? null : ModalRoute.of(panel);
        await perform(step.$3, step.$4);
        if (route is PopupRoute) {
          await route.completed.timeout(const Duration(seconds: 3));
          await WidgetsBinding.instance.endOfFrame;
        }
      case 'focusPace':
        if (!preset(display()).mobile) {
          throw StateError('Choose a phone layout');
        }
        final step = focusPaceReview.singleWhere((s) => s.$1 == parts.last);
        await perform(step.$3, step.$4);
      case 'focusStyle':
        if (!preset(display()).mobile) {
          throw StateError('Choose a phone layout');
        }
        final step = focusStyleReview.singleWhere((s) => s.$1 == parts.last);
        await perform(step.$3, step.$4);
      case 'focusReview':
        if (display() != 'phone') throw StateError('Choose the iPhone layout');
        final step = focusReview.singleWhere((step) => step.$1 == parts.last);
        await perform(step.$3, step.$4);
      case 'chapterJourney':
        if (display() != 'phone') throw StateError('Choose the iPhone layout');
        final step = chapterJourney.singleWhere(
          (step) => step.$1 == parts.last,
        );
        await perform(step.$3, step.$4);
      case 'phoneJourney':
      case 'catalogueReview':
      case 'discoveryReview':
      case 'bookReview':
      case 'printReview':
      case 'connectionReview':
      case 'voiceReview':
      case 'writingReview':
      case 'studyReview':
      case 'questionReview':
      case 'passageReview':
        if (!_readerTours) {
          throw StateError('Select a phone, tablet or wide browser layout');
        }
        if (preset(display()).mobile &&
            const {'questionReview', 'voiceReview'}.contains(parts.first)) {
          throw StateError('Select a tablet or wide browser layout');
        }
        final plan = switch (parts.first) {
          'phoneJourney' => phoneJourney,
          'catalogueReview' => catalogueReview,
          'discoveryReview' => discoveryReview,
          'bookReview' => display() == 'phone' ? phoneBookReview : bookReview,
          'printReview' => printReview,
          'questionReview' => questionReview,
          'voiceReview' => voiceReview,
          'writingReview' => writingReview,
          'studyReview' => studyReview,
          'connectionReview' => connectionReview,
          _ => passageReview,
        };
        final step = plan.singleWhere((s) => s.$1 == parts.last);
        await perform(step.$3, step.$4);
      case 'listenGuide':
        if (!_readerTours) {
          throw StateError('Select a phone, tablet or wide browser layout');
        }
        final (action, expected) = switch (parts.last) {
          'scope' => (
            controls.containsKey('Book') ? 'Chapter' : 'More',
            'Book',
          ),
          'book' => ('Book', 'text:Mara'),
          'person' => ('text:Mara', 'Back to X-Ray'),
          'back' => ('Back to X-Ray', 'text:Jory'),
          'dismiss' => ('Close X-Ray', 'Minimize|Reading mode'),
          'tools' => ('More', 'Sleep timer'),
          'return' => ('X-Ray', 'Close X-Ray'),
          _ => throw StateError('Unknown listening guide action'),
        };
        await perform(action, expected);
        if (parts.last == 'return') await _guideReady();
      case 'settingsReview':
        if (!preset(display()).mobile) {
          throw StateError('Select a phone layout');
        }
        final step = settingsReview
            .followedBy(formReview)
            .singleWhere((s) => s.id == parts.last);
        await perform(step.target, step.expected);
      case 'accessReview':
        if (display() != 'phone') {
          throw StateError('Select the portrait iPhone');
        }
        final step = accessReview.singleWhere((s) => s.$1 == parts.last);
        await perform(step.$3, step.$4);
      case 'ownerReview':
        if (!_readerTours) {
          throw StateError('Select a phone, tablet or wide browser layout');
        }
        final steps = serverReview;
        final step = steps.singleWhere((s) => s.id == parts.last);
        await _scrollTo(step.target);
        await perform(step.target, step.expected);
      case 'accountMenu':
        if (!preset(display()).mobile) {
          throw StateError('Select a phone layout');
        }
        final (action, expected) = switch (parts.last) {
          'inbox' => ('row:Inbox', 'Mark all as read'),
          'inboxBack' || 'activityBack' => ('Back', 'row:Theme & text'),
          'activity' => ('row:Reading activity', 'Back'),
          'reading' => ('text:Theme & text', 'text:App theme'),
          'textSize' => ('text:Text size', 'text:Larger'),
          'sizeBack' => ('@back', 'text:App theme'),
          'news' => ('text:Notifications', 'text:New books'),
          'back' || 'newsBack' => ('Back', 'text:Theme & text'),
          'close' => ('Close', 'Account'),
          'reopen' => ('Account', 'row:Theme & text'),
          _ => throw StateError('Unknown settings action'),
        };
        await perform(action, expected);
      case 'askDraft':
        if (!_readerTours) {
          throw StateError('Select a phone, tablet or wide browser layout');
        }
        final (action, expected) = switch (parts.last) {
          'books' => ('@book', 'Catch me up'),
          'prompt' => ('@draftQuestion', 'Send'),
          'models' => ('@model', 'text:Swift|text:More from Studio'),
          'resume' => ('@keepModel', 'Send'),
          'history' => ('All chats', 'text:Chats'),
          'return' => ('@resumeDraft', 'Send'),
          _ => throw StateError('Unknown draft action'),
        };
        await perform(action, expected);
      case 'reviewNote':
        if (!_readerTours) {
          throw StateError('Select a phone, tablet or wide browser layout');
        }
        if (controls.containsKey('@olderNotes')) await _olderNotes();
        final (action, expected) = switch (parts.last) {
          'practice' => ('Practice', 'Reveal answer'),
          'reveal' => ('Reveal answer', 'Try again'),
          'again' => ('Try again', 'Reveal answer'),
          'note' => ('Note', 'Read passage'),
          'source' => ('Read passage', '@page'),
          'back' => ('@back', 'Read passage'),
          'filter' => ('#maps', 'Cancel'),
          'clear' => ('Cancel', 'text:Recent Notes'),
          'reopen' => ('The missing bridge The River Gate', '@detail'),
          _ => throw StateError('Unknown review action'),
        };
        await perform(action, expected);
      case 'notebook':
        if (!_readerTours) {
          throw StateError('Select a phone, tablet or wide browser layout');
        }
        final (action, expected) = switch (parts.last) {
          'tools' => ('Notebook tools', 'Select notes'),
          'select' => ('Select notes', 'Stop selecting'),
          'mark' => ('The missing bridge The River Gate', 'Suggest for 1'),
          'stop' => ('Stop selecting', 'text:Recent Notes'),
          'highlights' => ('Highlights', 'text:Highlights'),
          'return' => ('Notes', 'text:Recent Notes'),
          'search' => ('Search notes, books or #tags', '@input'),
          'cancel' => ('Cancel', 'text:Recent Notes'),
          _ => throw StateError('Unknown notebook action'),
        };
        await _openOlderNotesFor(action);
        await perform(action, expected);
      case 'contents':
        final (action, expected) = switch (parts.last) {
          'open' => ('Contents', 'Chapters|Bookmarks'),
          'marks' => (
            'Bookmarks',
            'text:No bookmarks yet.|text:No bookmarks yet',
          ),
          'list' => ('Chapters|Contents', 'text:The map room'),
          'dismiss' => ('Close', '@page'),
          'reveal' => (
            '@center',
            preset(display()).mobile ? 'More' : 'Contents',
          ),
          _ => throw StateError('Unknown contents action'),
        };
        await perform(action, expected);
      case 'appearance':
        if (parts.last == 'dismiss') {
          await perform('Close', '@page');
        } else {
          final step = appearanceReview.singleWhere((s) => s.$1 == parts.last);
          await perform(step.$3, step.$4);
        }
      case 'resize':
        final target = preset(parts.last);
        if (target.couch == preset(display()).couch) resize(target.name);
      case 'step':
        await step(parts[1], int.parse(parts[2]));
      case 'settle':
        await _wait('@art');
        await Future<void>.delayed(const Duration(milliseconds: 420));
      case 'snapshot':
        await WidgetsBinding.instance.endOfFrame;
        final boundary =
            canvas.currentContext!.findRenderObject()! as RenderRepaintBoundary;
        final image = await boundary.toImage(
          pixelRatio: parts.last == 'small' ? 0.48 : 1,
        );
        try {
          final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
          return 'data:image/png;base64,${base64Encode(bytes!.buffer.asUint8List())}';
        } finally {
          image.dispose();
        }
    }
    final c = controls;
    final page = c['@page']?.widget as PageBody?;
    final stage = c['@focus']?.widget as FocusStage?;
    final dock = c['@mini']?.widget as MiniPlayer?;
    final player = c['@listen'];
    final route = player == null ? null : ModalRoute.of(player);
    final listening =
        (c['@listen']?.widget as ListenView?)?.reader ?? dock?.item.voice?.r;
    return jsonEncode({
      'display': display(),
      'controls': c.keys
          .where((k) => !k.startsWith('text:') && !k.startsWith('row:'))
          .toList(),
      'front': [
        for (final MapEntry(:key, :value) in c.entries)
          if (!key.startsWith('text:') &&
              ModalRoute.of(value)?.isCurrent != false)
            key,
      ],
      'href': page?.reader.href ?? stage?.r.href ?? listening?.href,
      if (page?.reader.citedRange case final range?)
        'citation': [range.start, range.end],
      if (page?.reader.visiblePage case final visible?)
        'visible': [visible.start, visible.end],
      'offset': page?.reader.offset ?? stage?.r.offset ?? listening?.offset,
      'narrating': dock?.item.player.playing ?? listening?.narrating?.call(),
      'compact': dock?.compact,
      'pull': inspection?.animation?.value,
      if (lift != null) 'lift': lift?.progress,
      if (route is ReaderRoute<Object?>) 'touchPull': route.displacement,
      'speed': stage?.r.look.speedIndex,
      if (stage != null && preset(display()).mobile) ...{
        'wpm': stage.r.wpm,
        'word': stage.r.word,
      },
      if (page != null) ...{
        'pageTone': page.reader.look.theme.name,
        'pageSerif': page.reader.look.serif,
        'pageSpacing': page.reader.look.spacing,
      },
      'focus': FocusManager.instance.primaryFocus?.debugLabel,
    });
  }
}
