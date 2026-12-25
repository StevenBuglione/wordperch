import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../i18n/language.dart';
import '../server/director.dart';
import '../server/home_card.dart';
import '../server/moment.dart';
import 'server_words.dart';

class ServerCard extends StatelessWidget {
  const ServerCard(
    this.bird,
    this.said, {
    required this.state,
    this.books = true,
    this.since,
    this.share,
    this.act,
    this.putOff,
    super.key,
  });
  final HomeDirector bird;
  final ServerSaid said;
  final HomeState state;
  final bool books;
  final String? since;
  final double? share;
  final VoidCallback? act, putOff;

  @override
  Widget build(BuildContext context) {
    final moment = HomeMoment(HomeMoment.clock, state, books: books);
    return SceneCard(
      bird,
      moment,
      picture: birdSaid(context.words, moment),
      tapBird: state == HomeState.update ? act : null,
      words: NewsChange(
        child: CardWords(
          key: ValueKey(said.title),
          said.title,
          note: said.note,
          since: since,
          share: share,
          action: said.action,
          act: act,
          later: said.later,
          putOff: putOff,
        ),
      ),
    );
  }
}

mixin KeepsBird<T extends StatefulWidget> on State<T>, TickerProvider {
  late final bird = HomeDirector(clock: this, state: firstState);
  bool _opened = false;

  static final _met = Expando<bool>();
  HomeState get firstState;
  Api? get greets;

  bool _meets() {
    final api = greets;
    if (_opened || api == null || _met[api] == true) return false;
    return _met[api] = true;
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final still = MediaQuery.disableAnimationsOf(context);
    if (_opened && bird.still == still) return;
    final arrives = _meets();
    _opened = true;
    bird.open(still: still, arrives: arrives);
  }

  @override
  void dispose() {
    bird.dispose();
    super.dispose();
  }
}

class ServerAway extends StatefulWidget {
  const ServerAway(this.failure, this.again, {super.key});
  final Object failure;
  final VoidCallback again;

  @override
  State<ServerAway> createState() => _ServerAwayState();
}

class _ServerAwayState extends State<ServerAway>
    with SingleTickerProviderStateMixin, KeepsBird<ServerAway> {
  @override
  HomeState get firstState => HomeState.unreachable;

  @override
  Api? get greets => null;

  @override
  Widget build(BuildContext context) => ServerCard(
    bird,
    unreachableSaid(context.words, widget.failure),
    state: firstState,
    act: widget.again,
  );
}
