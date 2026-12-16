import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../kit.dart';
import '../components.dart';
import 'layout.dart';

class RecapSetup extends StatefulWidget {
  const RecapSetup(this.initial, this.scopes, this.start, {super.key});
  final Json initial, scopes;
  final ValueChanged<Json> start;
  @override
  State<RecapSetup> createState() => _RecapSetupState();
}

class _RecapSetupState extends State<RecapSetup> {
  Json get data => widget.scopes;
  late final chapter = widget.initial['chapter'] as int?;
  late final end = data['upTo'] as int;
  late final current = data['current'] as Json?;
  late final since = data['since'] as Json?;
  late String scope = chapter != null
      ? 'chapter'
      : since != null
      ? 'since'
      : 'all';
  late String depth = widget.initial['depth'] == 'deep' ? 'deep' : 'quick';
  String name = '';
  String get boundary {
    final title = current?['title'];
    final label = 'Chapter $end${title == null ? '' : ', ‘$title’'}';
    if (scope == 'chapter') {
      return chapter == null || chapter == end ? label : 'Chapter $chapter';
    }
    final from = scope == 'since' ? (since?['from']) : 1;
    return '${from == end ? '' : 'Chapters $from–$end  ·  '}Up to $label';
  }

  void start() => widget.start({
    'mode': 'recap',
    'depth': depth,
    'choice': ?widget.initial['choice'],
    if (scope == 'chapter') 'chapter': ?chapter ?? current?['from'],
    if (scope == 'since') 'from': ?since?['from'],
    if (name.isNotEmpty) 'person': name,
  });
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final names = (data['people'] as List? ?? const []).cast<String>();
    Widget heading(String s) => Padding(
      padding: const EdgeInsets.only(top: 22, bottom: 8),
      child: text(s, tv ? 25 : 17, bold: true),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        heading('What to cover'),
        Options(
          {
            'chapter': chapter != null && chapter != end
                ? 'Chapter $chapter'
                : 'This chapter',
            if (since != null) 'since': 'Since you last read',
            'all': 'Everything so far',
          },
          scope,
          (s) => setState(() => scope = s),
        ),
        gap(8),
        Semantics(
          liveRegion: true,
          child: text(boundary, tv ? 24 : 16, color: muted),
        ),
        heading('Length'),
        Options(
          const {'quick': 'Brief', 'deep': 'Detailed'},
          depth,
          (s) => setState(() => depth = s),
        ),
        if (names.isNotEmpty) ...[
          heading('Perspective'),
          Options(
            {'': 'The book’s order', for (final n in names) n: n},
            name,
            (s) => setState(() => name = s),
          ),
        ],
        gap(24),
        text(
          'Recaps use only what you’ve read. Nothing is sent until you choose Recap.',
          tv ? 22 : 15,
          color: muted,
        ),
        gap(16),
        action(
          'Recap',
          Icons.auto_stories_outlined,
          start,
          tv: tv,
          primary: true,
        ),
      ],
    );
  }
}
