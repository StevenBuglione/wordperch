// Native resource and browser manifest contracts. No SDK, network, device or image library.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const read = name => readFileSync(new URL('../../' + name, import.meta.url));
const source = name => read(name).toString('utf8');
const web = 'design/brand/web/';
const host = 'apps/flutter/web_reader/';
const android = 'apps/flutter/android/app/src/main/res/';
function png(path, width, height = width, type = 2) {
    const data = read(path);
    assert.equal(data.toString('hex', 0, 8), '89504e470d0a1a0a', path);
    assert.deepEqual([data.readUInt32BE(16), data.readUInt32BE(20), data[24], data[25]],
        [width, height, 8, type], path);
}

test('Apple catalog keeps solid black for both full color appearances and supplies a grayscale tint', () => {
    const root = 'apps/flutter/ios/Runner/Assets.xcassets/AppIcon.appiconset/';
    const {images} = JSON.parse(source(root + 'Contents.json'));
    const modes = new Map(images.map(icon => [icon.appearances?.[0].value ?? 'any', icon]));
    assert.equal(images.length, 3);
    for (const [name,type] of [['any',2],['dark',2],['tinted',0]]) {
        const icon = modes.get(name);
        assert.equal(icon.idiom, 'universal');
        assert.equal(icon.platform, 'ios');
        assert.equal(icon.size, '1024x1024');
        if (name !== 'any') assert.equal(icon.appearances[0].appearance, 'luminosity');
        png(root + icon.filename, 1024, 1024, type);
        if (name !== 'tinted') assert.deepEqual(read(root + icon.filename), read('design/brand/icon-1024.png'));
    }
});

test('Android adaptive icon uses a black field, with matching normal and themed silhouettes', () => {
    const adaptive = source(android + 'mipmap-anydpi-v26/ic_launcher.xml');
    assert.ok(adaptive.includes('<background android:drawable="@android:color/black"'));
    for (const name of ['foreground','monochrome']) {
        const id = 'ic_launcher_' + name;
        assert.ok(adaptive.includes('<' + name + ' android:drawable="@drawable/' + id + '"'));
        const drawable = source(android + 'drawable/' + id + '.xml');
        assert.ok(drawable.includes('android:scaleX="0.72" android:scaleY="0.72"'));
        const paths = Array.from(source('design/brand/' + name + '.svg').matchAll(/ d="([^"]+)"/g), m => m[1]);
        assert.ok(paths.length);
        assert.deepEqual(Array.from(drawable.matchAll(/android:pathData="([^"]+)"/g), m => m[1]), paths);
    }
    assert.match(source('apps/flutter/android/app/src/main/AndroidManifest.xml'), /android:banner="@mipmap\/tv_banner"/);
    for (const [density,width] of Object.entries({mdpi:160,hdpi:240,xhdpi:320,xxhdpi:480,xxxhdpi:640}))
        png(android + 'mipmap-' + density + '/tv_banner.png', width, width*9/16);
});

test('reader installs under its own path with web icons and a touch icon', () => {
    const page = source(host + 'index.html');
    const manifest = JSON.parse(source(web + 'manifest.webmanifest'));
    for (const name of ['scope','id','start_url']) assert.equal(manifest[name], './');
    assert.equal(manifest.display, 'standalone');
    assert.match(page,/rel="manifest" href="manifest.webmanifest"/);
    assert.equal(manifest.theme_color, '#151518');
    const metas = Object.fromEntries(Array.from(page.matchAll(/<meta name="([^"]+)" content="([^"]*)">/g), m => [m[1],m[2]]));
    assert.equal(metas['mobile-web-app-capable'], 'yes');
    assert.equal(metas['apple-mobile-web-app-capable'], 'yes');
    assert.match(metas['apple-mobile-web-app-status-bar-style'], /^(black-translucent|default)$/);
    assert.match(metas.viewport, /(^|,)viewport-fit=cover(,|$)/);
    assert.doesNotMatch(metas.viewport, /user-scalable|maximum-scale/);
    for (const [name,size] of [['tab-16',16],['tab-32',32],['apple-touch-icon',180]]) {
        assert.ok(page.includes('href="brand/' + name + '.png"'));
        png(web + 'brand/' + name + '.png',size);
    }
    assert.equal(manifest.background_color, '#151518');
    assert.deepEqual(manifest.icons.map(it => it.purpose), ['any','any','maskable']);
    for (const entry of manifest.icons) {
        assert.match(entry.src, /^brand\/[a-z0-9-]+\.png$/);
        const [w,h] = entry.sizes.split('x').map(Number);
        png(web + entry.src,w,h);
    }
});

test('container source builds include the shared install assets', () => {
    const dockerfile = source('deploy/Dockerfile');
    const includes = source('.dockerignore').split(/\r?\n/);
    assert.ok(includes.includes('!' + web + '**'));
    assert.ok(dockerfile.split(/\r?\n/).includes('COPY ' + web + ' ' + web));
    assert.match(dockerfile, /^FROM \$\{WORDPERCH_SERVER_IMAGE\}$/m);
    assert.match(dockerfile, /^RUN tools\/dev\/flutter-reader$/m);
    assert.match(dockerfile, /^COPY --from=reader \S+\/apps\/flutter\/build\/reader \/opt\/wordperch\/web$/m);
    assert.ok(includes.includes('apps/flutter/assets/*.jpg'));
    assert.ok(includes.includes('!apps/flutter/web_reader/**'));
    // tools/dev/flutter-reader labels the build with the release version at the root.
    assert.ok(includes.includes('!VERSION'));
    assert.match(dockerfile, /^COPY --chown=builder:builder VERSION \.\/$/m);
});

test('launcher artwork stays out of shared screens, startup and alerts', () => {
    assert.doesNotMatch(source(host + 'index.html').split('<body>')[1], /brand\//);
    assert.doesNotMatch(source(host + 'sw.js'), /brand\//);
    assert.doesNotMatch(source(android + 'drawable/ic_alert.xml'), /launcher|design\/brand/);
    assert.match(source(android + 'values-v31/styles.xml'), /windowSplashScreenAnimatedIcon">@android:color\/transparent/);
    assert.doesNotMatch(source('apps/flutter/lib/reader/welcome.dart'), /brand\/|wordperch_mark|app-512/);
});
