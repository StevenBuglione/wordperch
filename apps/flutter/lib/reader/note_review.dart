import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';
import '../data/api.dart';
import '../data/notebook.dart';
import '../domain/study_entry.dart';
import '../kit.dart';
import 'components.dart';

class CardRound extends StatefulWidget {
  const CardRound(this.notebook, this.cards, {super.key});
  final Notebook notebook;
  final List<Json> cards;
  @override
  State<CardRound> createState() => _CardRound();
}

class _CardRound extends State<CardRound> {
  int at = 0;
  bool revealed = false, saving = false;
  ({bool recalled, String id})? pending;
  Future<void> grade(bool recalled) async {
    if (saving || at >= widget.cards.length) return;
    final request = pending ??= (recalled: recalled, id: const Uuid().v4());
    setState(() => saving = true);
    try {
      await widget.notebook.grade(
        widget.cards[at]['review'] as Json,
        request.recalled,
        operation: request.id,
      );
      if (mounted) {
        setState(() {
          at++;
          revealed = false;
          pending = null;
        });
      }
    } catch (e) {
      if (mounted) {
        if (e is ApiFailure && (e.status == 404 || e.status == 409)) {
          toast(context, 'This card changed on another device.');
          Navigator.pop(context);
          return;
        }
        toast(context, humanError(e));
      }
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    if (at >= widget.cards.length) {
      return Subpage(
        'Review',
        Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              text(
                at == 0 ? 'You’re all caught up.' : '$at reviewed',
                tv ? 54 : 32,
                book: true,
              ),
              gap(26),
              action(
                'Done',
                Icons.check,
                () => Navigator.pop(context),
                primary: true,
                first: true,
                tv: tv,
              ),
            ],
          ),
        ),
      );
    }
    final card = widget.cards[at],
        entry = StudyEntry.parse(card['body'] as String);
    return Subpage(
      'Review',
      Center(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(24),
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: tv ? 1000 : 700),
            child: Column(
              key: ValueKey((at, revealed)),
              mainAxisSize: MainAxisSize.min,
              children: [
                text(
                  '${card["bookTitle"]}   ·   ${at + 1} of ${widget.cards.length}',
                  tv ? 25 : 16,
                  color: gold,
                  lines: 2,
                ),
                gap(26),
                text(
                  entry.front,
                  tv ? 56 : 32,
                  book: true,
                  height: 1.28,
                  align: TextAlign.center,
                  lines: 100,
                ),
                if (revealed) ...[
                  gap(24),
                  const Divider(),
                  gap(24),
                  text(
                    entry.back,
                    tv ? 38 : 22,
                    height: 1.5,
                    align: TextAlign.center,
                    lines: 200,
                  ),
                ],
                gap(35),
                if (saving)
                  const CircularProgressIndicator.adaptive()
                else if (!revealed)
                  action(
                    'Show answer',
                    Icons.visibility_outlined,
                    () => setState(() => revealed = true),
                    primary: true,
                    first: true,
                    tv: tv,
                  )
                else if (pending != null)
                  action(
                    'Retry this grade',
                    Icons.refresh,
                    () => grade(pending!.recalled),
                    tv: tv,
                    first: true,
                  )
                else
                  Wrap(
                    alignment: WrapAlignment.center,
                    spacing: 14,
                    runSpacing: 10,
                    children: [
                      action('Again', Icons.replay, () => grade(false), tv: tv),
                      action(
                        'Got it',
                        Icons.check,
                        () => grade(true),
                        primary: true,
                        first: true,
                        tv: tv,
                      ),
                    ],
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
