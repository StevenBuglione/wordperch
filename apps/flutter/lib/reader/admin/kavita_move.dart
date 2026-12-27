import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_libraries.dart';
import '../../ui/leave_page.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import '../setup/problem.dart';
import 'common.dart';
import 'library_words.dart';
import 'phone_style.dart';

enum MoveOutcome { moved, outdated }

class KavitaMove extends StatefulWidget {
  const KavitaMove(this.api, this.review, this.authKey, {super.key});
  final Api api;
  final Json review;
  final String authKey;

  @override
  State<KavitaMove> createState() => _KavitaMoveState();
}

class _KavitaMoveState extends State<KavitaMove> {
  static const _green = Color(0xff28b856), _blue = Color(0xff3979ea);
  static const _orange = Color(0xffff8b12), _grey = Color(0xff787880);
  static const _outdated = {
    'source_review_expired',
    'source_changed',
    'source_review_target_changed',
  };

  bool _moving = false;

  Future<void> _move() async {
    if (_moving) return;
    setState(() => _moving = true);
    try {
      await holdPage(
        context,
        () => widget.api.get(
          Operation.activateSourceReplacement,
          body: {
            'reviewId': widget.review['reviewId'],
            'authKey': widget.authKey,
          },
        ),
      );
      if (mounted) leavePage(context, MoveOutcome.moved);
    } on Object catch (failure) {
      if (!mounted) return;
      if (failure case ApiFailure(:final code) when _outdated.contains(code)) {
        return leavePage(context, MoveOutcome.outdated);
      }
      toast(context, setupProblem(context.words, failure));
    } finally {
      if (mounted) setState(() => _moving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final archived = widget.review['archived'] as Json;
    String count(String name) => shownNumber(context, archived[name] as int);
    return PhoneOwnerStyle(
      child: PhoneSettingsPage(w.ownerLibraryMove, pictured: true, [
        _head(context),
        SettingsGroup(title: w.ownerLibraryMoveChanges, [
          SettingsLine(
            w.ownerLibraryMoveBooks,
            leading: const PlainTile(WpSymbol.library, _green),
          ),
          SettingsLine(
            w.ownerLibraryMovePeople,
            detail: w.ownerLibraryMovePeopleNote,
            value: count('readers'),
            leading: const PlainTile(WpSymbol.people, _blue),
          ),
        ]),
        SettingsGroup(
          title: w.ownerLibraryMoveKept,
          footer: w.ownerLibraryMoveKeptNote,
          [
            SettingsLine(
              w.ownerLibraryMoveOldBooks,
              value: count('titles'),
              leading: const PlainTile(WpSymbol.history, _grey),
            ),
            SettingsLine(
              w.ownerLibraryMovePlaces,
              value: count('checkpoints'),
              leading: const PlainTile(WpSymbol.bookmark, _orange),
            ),
          ],
        ),
        SettingsGroup(footer: w.ownerLibraryMoveFinal, [
          SettingsLine(
            w.ownerLibraryMoveNow,
            action: true,
            danger: true,
            open: _moving ? null : () => unawaited(_move()),
          ),
        ]),
      ]),
    );
  }

  Widget _head(BuildContext context) {
    final w = context.words, review = widget.review;
    final libraries = review['availableLibraries'] as int;
    final tones = Tones.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 4, 20, 28),
      child: Column(
        children: [
          const LibraryTile(LibrarySource.server, 'kavita', side: 76),
          const SizedBox(height: 14),
          for (final (line, color) in [
            ('${review['origin']}', tones.ink),
            (
              w.adminReplaceSummary(
                libraries,
                '${review['version']}'.replaceFirst(RegExp('^v'), ''),
                shownNumber(context, libraries),
              ),
              tones.secondary,
            ),
            (
              review['matchesCurrentInstallation'] == true
                  ? w.ownerLibraryMoveSame
                  : w.ownerLibraryMoveOther,
              tones.secondary,
            ),
          ])
            Text(
              line,
              textAlign: TextAlign.center,
              style: type(15, tracking: -.15, height: 1.34, color: color),
            ),
        ],
      ),
    );
  }
}
