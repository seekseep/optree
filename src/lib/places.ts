import cities from '@/data/cities.json'

export type Place = { name: string; pref: string; city: string; kana: string }

// 市区町村の名前と読み。code4fukui/localgovjp(CC0)から、政令指定都市の区を除いて作った
const PLACES: Place[] = Object.entries(cities).flatMap(([pref, list]) => list.map((line) => {
  const [city, kana] = line.split(' ')
  return { name: pref + city, pref, city, kana }
}))

/** 変換の途中でも探せるように、カタカナをひらがなにし、打ちかけのローマ字を外す */
const tidy = (text: string) => text.normalize('NFKC').replace(/\s/g, '').replace(/[ァ-ヶ]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0x60)).replace(/[a-z]+$/i, '')
const KEYS = PLACES.map((p) => ({ place: p, name: tidy(p.name), city: tidy(p.city) }))

/** 市区町村を名前か読みで探す。市区町村の頭から合うものを先に出す */
export function findPlaces(text: string): Place[] {
  const word = tidy(text)
  if (!word || PLACES.some((p) => p.name === text.trim())) return []
  const rank = ({ place, name, city }: (typeof KEYS)[number]) =>
    city.startsWith(word) || place.kana.startsWith(word) ? 0 : name.startsWith(word) ? 1 : name.includes(word) ? 2 : 3
  return KEYS.map((k) => [rank(k), k.place] as const).filter(([r]) => r < 3).sort((a, b) => a[0] - b[0]).slice(0, 50).map(([, p]) => p)
}
