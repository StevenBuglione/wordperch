import 'api.dart';
import 'progress.dart';
import 'which_reading.dart';

typedef AskedPlace = ({String key, String href, int offset, bool begins});

const _kept = 'placeAsked';

AskedPlace? askedIn(Json kept) => switch (kept[_kept]) {
  {
    'operation': final String key,
    'href': final String href,
    'offset': final int offset,
  } =>
    (
      key: key,
      href: href,
      offset: offset,
      begins: (kept[_kept] as Map)['begins'] == true,
    ),
  _ => null,
};

Json keptAsked(AskedPlace? asked) => {
  if (asked != null)
    _kept: {
      'operation': asked.key,
      'href': asked.href,
      'offset': asked.offset,
      if (asked.begins) 'begins': true,
    },
};

typedef Settled = ({int revision, WhichReading reading, bool all});

extension AskAgain on Progress {
  Future<Settled?> askAgain(
    AskedPlace? asked, {
    required String href,
    required int offset,
    required int revision,
    required WhichReading reading,
  }) async {
    if (asked == null) return null;
    final SaveResult result;
    try {
      result = await save(
        href: asked.href,
        offset: asked.offset,
        revision: revision,
        key: asked.key,
        reading: (known: reading.known, begins: asked.begins),
      );
    } on ApiFailure catch (failure) {
      if (failure.status == 400 || failure.status == 409) return null;
      rethrow;
    }
    if (result.moved) return null;
    final arrived = result.current!.revision;
    final now = reading.after(began, revision: arrived, begins: asked.begins);
    return (
      revision: arrived,
      reading: now,
      all: asked.href == href && asked.offset == offset && !now.begins,
    );
  }
}
