import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../domain/helper_suggestion.dart';
import '../../../kit.dart';
import '../../../ui/catch_up/runs_on.dart';
import '../../../ui/faded_glass.dart';
import '../../../ui/haptics.dart';
import '../../../ui/stage/look.dart';
import '../../front/parts.dart' show giantText;
import '../../helpers/suggested.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import 'run.dart';

class LiveChange extends StatefulWidget {
  const LiveChange(
    this.run,
    this.look,
    this.suggested, {
    required this.tallest,
    super.key,
  });
  final StageRun run;
  final StageLook look;
  final HelperSuggestion suggested;
  final double tallest;

  @override
  State<LiveChange> createState() => _LiveChangeState();
}

class _LiveChangeState extends State<LiveChange> with KeepsSuggestion {
  static const _stays = Duration(seconds: 8);
  Timer? _leaving;

  @override
  LibrarySession get session => widget.run.talk.desk.session;
  @override
  HelperSuggestion get change => widget.suggested;

  @override
  void dispose() {
    _leaving?.cancel();
    super.dispose();
  }

  @override
  Future<void> look() async {
    await super.look();
    _leaves();
  }

  @override
  Future<void> keep() async {
    await super.keep();
    _leaves();
  }

  void _leaves() {
    if (mounted && state != SuggestionState.open) {
      _leaving ??= Timer(_stays, widget.run.leaveChange);
    }
  }

  Widget _choice(
    String label,
    Color color,
    VoidCallback? press, {
    bool busy = false,
  }) {
    final face = Padding(
      padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 10,
        children: [
          if (busy)
            SizedBox.square(
              dimension: 18,
              child: CircularProgressIndicator(strokeWidth: 2.2, color: color),
            ),
          Flexible(child: Text(label, style: widget.look.detail(color))),
        ],
      ),
    );
    return GlassSurface(
      radius: UiCorner.group,
      child: press == null
          ? Semantics(
              button: true,
              enabled: false,
              label: label,
              excludeSemantics: true,
              child: face,
            )
          : Press(label, press, face, grow: false, radius: UiCorner.group),
    );
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final told = outcome(context);
    final said = BesideGlass(
      Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          named(44),
          gap(14),
          SuggestedWords(change, kept: state == SuggestionState.kept),
        ],
      ),
    );
    final answer = Semantics(
      liveRegion: looked,
      child: told == null
          ? Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                _choice(
                  words.helpersKeepChange,
                  GlassSurface.selection(context),
                  looked && !keeping ? () => unawaited(keep()) : null,
                  busy: keeping,
                ),
                _choice(words.helpersNotNow, widget.look.ink, () {
                  Haptics.press();
                  widget.run.leaveChange();
                }),
              ],
            )
          : BesideGlass(told),
    );
    final together = giantText(context);
    return ConstrainedBox(
      constraints: BoxConstraints(maxHeight: widget.tallest),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
        child: Semantics(
          container: true,
          explicitChildNodes: true,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              gap(16),
              Flexible(
                child: together
                    ? SingleChildScrollView(
                        primary: false,
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [said, gap(16), answer],
                        ),
                      )
                    : RunsOn(
                        child: SingleChildScrollView(
                          primary: false,
                          child: said,
                        ),
                      ),
              ),
              if (!together) ...[gap(16), answer],
              gap(6),
            ],
          ),
        ),
      ),
    );
  }
}
