---
title: "09 Bodenkunde, Geologie Schweiz und Atlas-Praxis"
subject: "Geografie"
chapter: 9
tags:
  - passerelle2027
  - geografie
  - bodenkunde
  - geologie-schweiz
  - weltatlas
  - ipcc
bm_gap: "sehr hoch"
status: "offen"
estimated_hours: 14
---

# 09 Bodenkunde, Geologie Schweiz und Atlas-Praxis

Dieses Vertiefungskapitel schliesst die zentrale Lücke zwischen der Berufsmaturität und den SMK-2023-Anforderungen der Passerelle in der physischen Geografie und Methodenkompetenz. Du verbindest pedologische Prozesse, die komplexe Geologie der Schweiz, die souveräne Arbeit mit dem Schweizer Weltatlas sowie aktuelle Klimaszenarien des IPCC (AR6) und von CH2018.

## Lernziele (SMK-Richtlinien)

- [ ] Du kannst Aufbau, Körnung, Gefüge, Bodenhorizonte (`O`, `A`, `E`, `B`, `C`, `G`, `S`) sowie bodenbildende Faktoren und Prozesse fachsprachlich korrekt analysieren.
- [ ] Du unterscheidest zentrale Bodentypen (Braunerde, Podsol, Schwarzerde, Gley, Rendzina, Ferralsol) anhand ihrer Horizontfolge, chemischen Eigenschaften und Nutzung.
- [ ] Du beurteilst Bodendegradation, Erosion und Bodenversiegelung sowie Massnahmen des nachhaltigen Bodenschutzes in der Schweiz.
- [ ] Du erklärst die drei geologischen Grossräume der Schweiz (Jura, Mittelland, Alpen), den alpinen Deckenbau, Molasse und Nagelfluh sowie die Entstehung glazialer Landschaftsformen im Quartär.
- [ ] Du wendest Koordinatensysteme (WGS84 vs. LV95), Massstäbe, Flächenmassstäbe, Höhenlinien, Reliefprofile und thematische Karten sicher an und wertest Klimadiagramme nach Walter-Lieth aus.
- [ ] Du interpretierst die IPCC-AR6-SSP-Szenarien, Strahlungsantrieb, $\text{CO}_2$-Äquivalente, Kippelemente und die Kernaussagen der Schweizer Klimaszenarien CH2018.

---

## 1. Bodenkunde (Pedologie)

Der Boden ist die belebte, poröse oberste Verwitterungsschicht der Erdkruste (Pedosphäre). Er entsteht im Zusammenspiel von Lithosphäre, Atmosphäre, Hydrosphäre und Biosphäre und erfüllt lebenswichtige Funktionen als Pflanzenstandort, Wasserspeicher, Schadstofffilter und Kohlenstoffsenke.

### 1.1 Bodenbestandteile, Körnung und Gefüge

Ein idealer, mittelgründiger landwirtschaftlicher Oberboden setzt sich volumenmässig ungefähr aus **45 % mineralischer Substanz**, **5 % organischer Substanz (Humus und Edaphon)**, **25 % Bodenwasser** und **25 % Bodenluft** zusammen. Das Verhältnis zwischen Wasser und Luft ist dynamisch und hängt von Niederschlag, Verdunstung und Porengrössenverteilung ab.

Die **Körnung (Textur/Bodenart)** beschreibt ausschliesslich die Korngrössenzusammensetzung der Feinbodenfraktion ($\le 2\,\text{mm}$). Grössere Bestandteile ($> 2\,\text{mm}$) heissen **Bodenskelett** (Kies, Steine, Blöcke).

| Fraktion | Korndurchmesser | Wasser | Durchlüftung | Nutzung / KAK |
| :--- | :--- | :--- | :--- | :--- |
| **Sand (S)** | $0{,}063-2\,\text{mm}$ | gering | sehr hoch | leicht; tiefe KAK |
| **Schluff (U)** | $0{,}002-0{,}063\,\text{mm}$ | sehr hoch | mittel | verschlämmungsanfällig |
| **Ton (T)** | $<0{,}002\,\text{mm}$ | hoch | gering (Staunässe) | schwer; sehr hohe KAK |
| **Lehm (L)** | Mischung | hoch | gut | ideal (Ackerbau) |

> [!info] Bodenart vs. Bodentyp
> Verwechsle in der Prüfung niemals **Bodenart** und **Bodentyp**. Die *Bodenart* (z. B. sandiger Lehm) bezieht sich rein auf die Körnung. Der *Bodentyp* (z. B. Braunerde, Podsol) bezeichnet den gesamten Entwicklungszustand des Bodenprofils mit seiner charakteristischen Horizontfolge.

Das **Bodengefüge** beschreibt die räumliche Anordnung der Teilchen zu Aggregaten: **Krümelgefüge** (locker, porenreich, optimal im humosen A-Horizont), **Polyedergefüge** (kantige Aggregate in tonreicheren B-Horizonten), **Prismen-/Säulengefüge** (vertikal in wechselnd feuchten Tonböden), **Plattengefüge** (horizontal verdichtet, oft Maschinenschaden) und **Einzelkorngefüge** (lose Körner, z. B. Sand).

### 1.2 Bodenhorizonte

Ein Bodenprofil wird von oben nach unten in diagnostische **Haupt- bzw. Mineralhorizonte** gegliedert (nach internationaler/schweizerischer Nomenklatur):

| Horizont | Merkmale |
| :--- | :--- |
| **O** | Organische Auflage (Streu, Moder, Rohhumus; Wald) |
| **A** | Humoser mineralischer Oberboden (`Ah` humos, `Ap` gepflügt) |
| **E** | Auswaschungshorizont; fahl-grau, verarmt an Fe/Al/Ton (Podsol) |
| **B** | Verwitterter/eingewaschener Unterboden (`Bv`, `Bt`, `Bs`/`Bh`) |
| **C** | Unverwittertes Ausgangsgestein (Moräne, Löss, Granit, Kalk) |
| **G** | **Grundwasserhorizont** (`Go` Rostflecken, `Gr` grau-blau) |
| **S** | **Stauwasserhorizont** (`Sw` gebleicht, `Sd` dicht; Pseudogley) |

### 1.3 Bodenbildende Faktoren und Prozesse

Nach der klassischen Gleichung von Dokuchaev und Jenny entsteht jeder Boden als Funktion von sechs Faktoren:

$$\text{Boden} = f(\text{Ausgangsgestein},\; \text{Klima},\; \text{Relief},\; \text{Lebewesen},\; \text{Zeit},\; \text{Mensch})$$

Im Lauf der Pedogenese laufen charakteristische **bodenbildende Prozesse** ab:

```mermaid
flowchart TD
    A["Ausgangsgestein (C-Horizont)"] --> B["Physikalische & chemische Verwitterung"]
    B --> C["Humifizierung & Mineralisierung"]
    C --> D{"Klima & Wasserhaushalt"}
    D -->|"kühl-feucht, sauer"| E["Podsolierung (Auswaschung E -> Bsh)"]
    D -->|"gemässigt humid"| F["Verbraunung, Verlehmung & Lessivierung"]
    D -->|"dauerhaftes Grundwasser"| G["Vergleyung (Go / Gr)"]
    D -->|"tropisch warm-feucht"| H["Desilifizierung & Ferrallitisierung"]
```

- **Verbraunung & Verlehmung:** Eisenoxide (z. B. Goethit) färben den B-Horizont braun; Silikate werden zu Tonmineralen umgebildet.
- **Lessivierung:** Tonverlagerung aus dem Ober- in den Unterboden (`Bt`-Horizont) bei mässig sauren Verhältnissen.
- **Podsolierung:** Unter stark saurer Nadelwaldstreu (Rohhumus, $\text{pH} < 4{,}5$) werden Eisen, Aluminium und Humusstoffe chelatiert, aus dem `E`-Horizont ausgewaschen und im `Bh`/`Bs`-Horizont (Ortstein) wieder ausgefällt.
- **Humifizierung vs. Mineralisierung:** Beim Aufbau werden abgestorbene Pflanzenreste zu stabilen Huminstoffen umgebaut; beim Abbau zerlegen Destruenten die organische Substanz vollständig in $\text{CO}_2$, $\text{H}_2\text{O}$ und pflanzenverfügbare Nährsalze.
- **Vergleyung:** Bei Sauerstoffmangel im Grundwasser werden $\text{Fe}^{3+}$-Ionen zu wasserlöslichen $\text{Fe}^{2+}$-Ionen reduziert (grau-blau). Im Schwankungsbereich oxidiert das Eisen wieder zu rostbraunen Flecken.

### 1.4 Boden-pH und Basensättigung

Der **pH-Wert** misst die Wasserstoffionen-Konzentration in der Bodenlösung auf einer logarithmischen Skala:

$$\text{pH} = -\log_{10}\!\left(a(\text{H}^+)\right)$$

Sinkt der pH-Wert um 1 Einheit (z. B. von $6{,}0$ auf $5{,}0$), verzehnfacht sich die Säurestärke. Die **Basensättigung (BS)** gibt den prozentualen Anteil basischer Kationen ($\text{Ca}^{2+}, \text{Mg}^{2+}, \text{K}^+, \text{Na}^+$) an der effektiven Kationenaustauschkapazität ($\text{KAK}_{\text{eff}}$) an:

$$\text{BS}\,[\%] = \frac{\sum\left(\text{Ca}^{2+} + \text{Mg}^{2+} + \text{K}^+ + \text{Na}^+\right)}{\text{KAK}_{\text{eff}}} \cdot 100$$

Hohe Basensättigung ($> 80\,\%$) puffert Säuren ab und sorgt für hohe Bodenfruchtbarkeit (z. B. Schwarzerde, Rendzina). Niedrige Basensättigung ($< 20\,\%$) führt zur Freisetzung von wurzeltoxischem $\text{Al}^{3+}$ (z. B. Podsol, Ferralsol).

### 1.5 Wichtige Bodentypen im Überblick

| Bodentyp | Horizontfolge | pH | Verbreitung | Nutzung / Besonderheit |
| :--- | :--- | :--- | :--- | :--- |
| **Braunerde** | `Ah–Bv–C` | $5{,}0-7{,}0$ | Mittelland (gemässigt-humid) | sehr guter Acker- und Waldboden |
| **Podsol** | `O–Ah–E–Bh/Bs–C` | $3{,}0-4{,}5$ | Alpen, Nadelwald, Silikat | nährstoffarm, stark versauert; Ortstein |
| **Schwarzerde** | `Ah–C` (`Ah` $>40\,\text{cm}$) | $6{,}5-8{,}0$ | Steppen, Löss (Ukraine, Prärie) | fruchtbarster Boden der Erde |
| **Gley** | `Ah–Go–Gr` | $5{,}0-7{,}5$ | Flussauen, Grundwassereinfluss | Dauergrünland; Staunässegefahr |
| **Rendzina** | `Ah–C` (flach) | $7{,}0-8{,}5$ | Jura, Kalkalpen (Karbonatgestein) | humusreich, trockenheitsgefährdet |
| **Ferralsol** | `Ah–Bo–C` | $3{,}5-5{,}0$ | Immerfeuchte Tropen | nährstoffarm; geschlossener Kreislauf |

> [!warning] Prüfungsfalle: Tropischer Regenwald und Ferralsol
> Ein häufiger Irrtum lautet, tropische Regenwälder wüchsen auf fruchtbaren Böden. Tatsächlich ist der Ferralsol extrem nährstoffarm und stark verwittert. Nahezu alle Nährstoffe sind in der **lebenden Biomasse** gebunden. Wird der Regenwald gerodet, brechen Erträge nach 2–3 Jahren drastisch ein.

### 1.6 Bodendegradation, Erosion und Bodenschutz

Böden sind kaum erneuerbar: $1\,\text{cm}$ Neubildung dauert in Mitteleuropa 100–300 Jahre. Hauptgefahren sind **Wasser- und Winderosion** (Hangneigung, Brache, Starkregen), **Bodenverdichtung** (schwere Maschinen), **Bodenversiegelung** (Überbauung) sowie **Kontamination und Versalzung** (Schwermetalle, Pestizide, Bewässerung). In der Schweiz sichern die **Fruchtfolgeflächen (FFF)** mindestens $438\,560\,\text{ha}$ bestes Ackerland.

---

## 2. Geologie der Schweiz

Die Schweiz gliedert sich geologisch und geomorphologisch in drei prägende Grossräume: **Jura**, **Mittelland** und **Alpen**. Dieses Profil von Nordwesten nach Südosten spiegelt die tektonische Geschichte Europas seit dem Mesozoikum wider.

### 2.1 Die drei geologischen Grossräume im Vergleich

| Grossraum | Anteil | Gesteine | Entstehung | Formen |
| :--- | :--- | :--- | :--- | :--- |
| **Jura** | ~10 % | Kalk, Mergel, Trias-Salz/Gips | Fernschub-Faltengebirge | Antiklinalen, Klusen, Karst |
| **Mittelland** | ~30 % | Molasse (**Nagelfluh**), Schotter | Vorlandbecken (Saumtiefe) | Moränen, Drumlins, Seen |
| **Alpen** | ~60 % | Kristallin, Kalk, Flysch, Schiefer | Kollision, **Deckenbau** | Hörner, Grate, Trogtäler |

### 2.2 Alpenbildung und Plattentektonik

Zwischen Afrika (bzw. der **Adriatischen Mikroplatte**) und **Europa** lag im Mesozoikum (Trias–Kreide) das Meer der **Tethys**. Vor rund 100 Millionen Jahren begann Afrika nach Norden zu wandern. Durch **Subduktion** wurde der ozeanische Boden der Tethys unter die Adriatische Platte gedrückt. Mit der anschliessenden **Kontinent-Kontinent-Kollision** (vor ca. 35–40 Mio. Jahren) wurden ganze Gesteinspakete aus dem ehemaligen Meeresboden abgeschert, übereinandergestapelt und um viele Kilometer nach Nordwesten überschoben.

### 2.3 Der alpine Deckenbau und die Zentralmassive

Im Gegensatz zu einfachen Faltengebirgen sind die Alpen ein **Deckengebirge**: Kilometermächtige Gesteinspakete (*Decken*) liegen als riesige Schuppen übereinander. Von unten (Nordwest) nach oben (Südost) folgt der klassische Stapel:

```mermaid
flowchart LR
    subgraph NW ["Nordwesten (Europa)"]
        J["Jura"] --> M["Mittelland (Molasse)"]
    end
    subgraph ALP ["Alpen: Tektonischer Deckenstapel"]
        M --> H["Helvetikum (Kalk, N-Rand Tethys)"]
        H --> ZM["Kristalline Zentralmassive (Aar, Gotthard, Mont Blanc)"]
        ZM --> P["Penninikum (Bündnerschiefer, Ophiolithe, Kristallin)"]
        P --> O["Ostalpin (Dolomit, Kalk, S-Rand Tethys)"]
        O --> S["Südalpin (Tessin, Südalpen)"]
    end
```

1. **Helvetikum:** Flachmeersedimente (vor allem Kalke und Mergel) vom ehemaligen europäischen Schelf. Sie bauen die steilen Nordalpenketten (z. B. Säntis, Pilatus, Eiger-Nordwand) auf.
2. **Kristalline Zentralmassive:** Aus der Tiefe emporgehobenes europäisches Grundgebirge (Granit, Gneis), das im Zentrum der Alpen aufgeschlossen ist: **Mont-Blanc-Massiv**, **Aarmassiv**, **Gotthardmassiv**.
3. **Penninikum:** Tiefseesedimente, metamorphe Schiefer (Bündnerschiefer) und Reste ozeanischer Kruste (*Ophiolithe* aus der Tethys) sowie kristalline Kerne; dominant im Wallis (Matterhorn-Basis) und in Graubünden.
4. **Ostalpin:** Gesteine des adriatisch-afrikanischen Kontinentalrands, die über das Penninikum geschoben wurden (z. B. Unterengadin, Dolomiten, sowie der obere Teil des **Matterhorns** als berühmter Erosionsrest / *Klippe*!).
5. **Südalpin:** Durch die **Insubrische Linie** (grosse tektonische Störungszone vom Wallis bis ins Veltlin) vom restlichen Alpenkörper getrennt; bildet die italienischsprachigen Südalpen.

> [!tip] Matterhorn als «afrikanischer» Gipfel
> Das Matterhorn ist ein Paradebeispiel der Deckenlehre: Sein Sockel gehört zum europäischen/ozeanischen **Penninikum**, seine markante Pyramide besteht hingegen aus der **Dent-Blanche-Decke**, die tektonisch dem **Ostalpin** (ehemals afrikanische Platte) zugerechnet wird.

### 2.4 Mittelland: Molasse und Nagelfluh

Während sich die Alpen heraushoben, senkte sich das nördliche Vorland zu einem tiefen Trog (Molassebecken) ab. Flüsse transportierten enorme Mengen Erosionsschutt aus den jungen Alpen ins Mittelland und lagerten ihn in vier klassischen Abfolgen ab:

- **Untere Meeresmolasse (UMM)** – feinkörnige Sande und Mergel.
- **Untere Süsswassermolasse (USM)** – Flussablagerungen und grosse Schuttfächer.
- **Obere Meeresmolasse (OMM)** – Sandsteine (z. B. Berner Sandstein) aus einem flachen Meeresarm.
- **Obere Süsswassermolasse (OSM)** – erneute Verlandung und Aufschüttung gewaltiger Flussdeltas.

Werden Flussschotter (Gerölle) im Molassebecken durch kalkigen Zement verkittet, entsteht **Nagelfluh** («Konglomerat»). Sie bildet markante Bergstöcke an den grossen Schuttfächern des Alpenrands (z. B. **Rigi**, **Hörnli**, **Napf**). Im Süden ist die Molasse oft stark gefaltet und aufgestellt (**Subalpine Molasse**), weiter nördlich liegt sie meist flach (**Mittelländische Molasse**).

### 2.5 Faltenjura vs. Tafeljura

Durch die späte Druckwelle der Alpenfaltung (*Fernschub*) wurde das Deckgebirge nördlich des Mittellands über einer weichen, wasserlöslichen Schmierschicht aus **Trias-Salz und Gips** abgeschert und gestaucht:

- **Faltenjura (Südwesten/Zentrum):** Die Kalkpakete wurden in parallele Sättel (**Antiklinalen**) und Mulden (**Synklinalen**) gelegt. Quer zur Faltenrichtung schneiden tiefe Erosionstäler (**Klusen**) durch die Ketten (z. B. Balsthal).
- **Tafeljura (Nordosten, z. B. Baselbiet, Aargau):** Der Fernschub erreichte hier nicht mehr die volle Wirkung; die Kalkschichten blieben weitgehend horizontal liegen, sind aber durch Brüche in Schollen zerstückelt.

### 2.6 Quartär: Eiszeiten und glaziale Landschaftsformen

In den letzten $2{,}6\,\text{Mio. Jahren}$ (Quartär) prägten mehrfache Kalt- und Warmzeiten das Schweizer Landschaftsbild entscheidend. Während des **Letzten Glazialen Maximums (LGM)** vor rund 24'000 Jahren (Würm-Eiszeit) bedeckten gewaltige Eismassen (Rhone-, Aare-, Reuss-, Linth- und Rheingletscher) fast das gesamte Mittelland bis an den Jurafuss.

| Formtyp | Begriff | Entstehung / Beispiel |
| :--- | :--- | :--- |
| Erosion | **Trogtal (U-Tal)** | Durch Eis verbreitertes V-Tal (Lauterbrunnental) |
| Erosion | **Kar / Rundhöcker** | Ursprungsmulde bzw. überschliffener Felshöcker |
| Akkumulation | **End-/Seitenmoräne** | Unsortierter Schutt am Gletscherrand (Zürichsee-Ende) |
| Akkumulation | **Drumlins** | Stromlinienförmige Grundmoränenhügel (Reusstal) |
| Akkumulation | **Findling (Erratiker)** | Ortsfremder Block (Mont-Blanc-Granit, Solothurn) |
| Glaziofluvial | **Schotterterrasse** | Schmelzwasserkiese mit Terrassenstufen |
| Zungenbecken | **Randalpenseen** | Übertiefte, moränengestaute Becken (Genfer-, Bodensee) |

---

## 3. Schweizer Weltatlas-Kartenkompetenz

Die sichere Kartenarbeit ist eine Kernkompetenz in der Passerelle-Prüfung. Du musst Lageinformationen exakt bestimmen, Distanzen und Flächen umrechnen, Geländeformen aus Höhenlinien lesen und thematische Karten kritisch beurteilen können.

### 3.1 Koordinatensysteme: WGS84 vs. LV95

| Merkmal | WGS84 | LV95 (Schweiz) |
| :--- | :--- | :--- |
| **Einheit** | Grad ($^\circ, ', ''$) / Dezimalgrad | **Meter** (`E` Ost, `N` Nord) |
| **Referenzpunkt** | Äquator / Greenwich | Bern: `E 2'600'000 / N 1'200'000` |
| **Reihenfolge** | Breite ($\varphi$), Länge ($\lambda$) | Erst **Ost (E)**, dann **Nord (N)** |
| **Einsatz** | Global (GPS, Weltatlas) | Schweiz (swisstopo-Landeskarten) |
| **Vorteil** | Weltweit einheitlich | Direkte Distanzrechnung (Pythagoras) |

> [!example] Distanzberechnung mit LV95-Koordinaten
> Punkt A liegt bei `E 2'600'000 / N 1'200'000` (Bern), Punkt B bei `E 2'603'000 / N 1'204'000`.
> Die direkte Luftliniendistanz beträgt:
> $$d = \sqrt{(\Delta E)^2 + (\Delta N)^2} = \sqrt{3000^2 + 4000^2} = \sqrt{25\,000\,000} = 5000\,\text{m} = 5{,}0\,\text{km}$$

### 3.2 Massstab, Flächenmassstab, Gefälle und Höhenüberhöhung

Der **Längenmassstab** $1:M$ gibt an, wie viele Einheiten in der Wirklichkeit einer Einheit auf der Karte entsprechen:

$$D_{\text{Natur}} = D_{\text{Karte}} \cdot M$$

Für den **Flächenmassstab** gilt das Quadrat des Längenmassstabs:

$$A_{\text{Natur}} = A_{\text{Karte}} \cdot M^2$$

> [!warning] Prüfungsfalle: Flächenmassstab
> Auf einer Karte $1:50\,000$ entspricht $1\,\text{cm}$ in der Natur $500\,\text{m}$ ($0{,}5\,\text{km}$). **Aber** $1\,\text{cm}^2$ auf der Karte entspricht **nicht** $0{,}5\,\text{km}^2$, sondern:
> $$1\,\text{cm}^2 \cdot (50\,000)^2 = 2{,}5 \cdot 10^9\,\text{cm}^2 = 0{,}25\,\text{km}^2 = 25\,\text{ha}$$

Für **Gefälle bzw. Steigung** zwischen zwei Punkten mit Höhenunterschied $\Delta h$ und Horizontaldistanz $d$ gilt:

$$\text{Steigung}\,[\%] = \frac{\Delta h}{d} \cdot 100 \qquad \text{und} \qquad \alpha = \arctan\!\left(\frac{\Delta h}{d}\right)$$

Beim Zeichnen eines **Reliefprofils** wird die Höhenachse oft gestreckt, um Geländeformen besser sichtbar zu machen. Der **Überhöhungsfaktor** $\ddot{U}$ vergleicht den Höhenmassstab mit dem Längenmassstab:

$$\ddot{U} = \frac{M_{\text{Länge}}}{M_{\text{Höhe}}}$$

*Beispiel:* Längenmassstab $1:100\,000$, Höhenmassstab $1:20\,000 \implies \ddot{U} = \frac{100\,000}{20\,000} = 5$-fache Überhöhung.

### 3.3 Thematische Kartentypen

| Kartentyp | Prinzip | Beispiel | Kritik / Fehlerquelle |
| :--- | :--- | :--- | :--- |
| **Choroplethen** | Flächenfärbung nach relativen Werten | Bevölkerungsdichte | **Keine absoluten Werte** (Flächenverzerrung) |
| **Diagrammkarte** | Lokalisierte Kreis-/Säulendiagramme | Stromproduktion | Für absolute Werte; Überlagerung in Städten |
| **Isoplethen** | Linien gleicher Wertigkeit | Isobaren, Isothermen | Suggeriert Stetigkeit bei dünnem Messnetz |
| **Anamorphose** | Fläche proportional zur Variable | $\text{CO}_2$ pro Land | Erschwert rasche geografische Orientierung |
| **Punktkarte** | Symbol = feste Menge | Windräder, Vieh | Kann falsche räumliche Präzision vortäuschen |

### 3.4 Klimadiagramm-Auswertung nach Walter-Lieth

Das Klimadiagramm nach Walter-Lieth standardisiert Temperatur und Niederschlag so, dass aride und humide Monate sofort optisch ablesbar sind:

- **Skalenverhältnis $1:2$:** $10^\circ\text{C}$ auf der linken Achse entsprechen exakt $20\,\text{mm}$ Niederschlag auf der rechten Achse.
- **Humide Monate:** Niederschlagskurve liegt **über** der Temperaturkurve ($N > 2T$, meist blau/senkrecht schraffiert).
- **Aride Monate:** Temperaturkurve liegt **über** der Niederschlagskurve ($N < 2T$, meist gepunktet/gelb).
- **$100\,\text{mm}$-Regel:** Ab $100\,\text{mm}$ Monatsniederschlag wechselt die rechte Achse auf einen gestauchten Massstab ($1:10$), um Starkregenmonate platzsparend darzustellen (oft dunkelblau/schwarz ausgefüllt = *perhumid*).
- **Weitere Pflichtangaben bei der Analyse:** Station, Höhe über Meer, geografische Breite (Nord-/Südhalbkugel erkennbar am Temperaturmaximum im Juli vs. Januar!), Jahresmitteltemperatur, Jahressumme des Niederschlags, Temperaturamplitude (Maritimität vs. Kontinentalität), Frostmonate (Balken unter $0^\circ\text{C}$).

---

## 4. IPCC-Szenarien und Klimaprojektionen Schweiz (CH2018)

Die Bewertung des globalen Klimawandels basiert auf den Sachstandsberichten des **Intergovernmental Panel on Climate Change (IPCC)**. Der aktuelle sechste Bericht (**AR6**) nutzt die **SSP-Szenarien** (*Shared Socioeconomic Pathways*), die sozioökonomische Entwicklungen (Bevölkerung, Wirtschaft, Klimapolitik) mit einem spezifischen **Strahlungsantrieb** bis zum Jahr 2100 koppeln.

### 4.1 Strahlungsantrieb und $\text{CO}_2$-Äquivalente

Der **Strahlungsantrieb** ($\Delta F$, *Radiative Forcing*, Einheit $\text{W/m}^2$) misst die Veränderung der Energiebilanz an der Obergrenze der Atmosphäre gegenüber dem vorindustriellen Niveau (ca. 1750). Ein positiver Wert bedeutet Netto-Erwärmung der Erde.

Um die Klimawirkung verschiedener Treibhausgase über 100 Jahre vergleichbar zu machen, verwendet man das **Treibhauspotenzial ($\text{GWP}_{100}$)** und rechnet Emissionen in **$\text{CO}_2$-Äquivalente ($\text{CO}_2\text{e}$)** um:

$$\text{CO}_2\text{e} = m_{\text{Gas}} \cdot \text{GWP}_{100}$$

| Gas | Typisches $\text{GWP}_{100}$ (AR6) | Hauptquellen |
| :--- | :--- | :--- |
| **$\text{CO}_2$** (Kohlendioxid) | $1$ | Fossile Brennstoffe, Zement, Landnutzungsänderung |
| **$\text{CH}_4$** (Methan) | ca. $28$ (biogen / fossil $\sim 29{,}8$) | Viehhaltung (Wiederkäuer), Reisanbau, Permafrost, Erdgaslecks |
| **$\text{N}_2\text{O}$** (Lachgas) | ca. $273$ | Stickstoffdünger, Landwirtschaft, chemische Industrie |

### 4.2 Die fünf Kernszenarien des IPCC AR6 (SSPs)

| Szenario | Pfad | $\Delta F$ (2100) | Erwärmung (2081–2100) |
| :--- | :--- | :--- | :--- |
| **SSP1-1.9** | Nachhaltig, Netto-Null ~2050 | $1{,}9\,\text{W/m}^2$ | **$1{,}4^\circ\text{C}$** ($1{,}5^\circ$-Ziel) |
| **SSP1-2.6** | Starke Emissionssenkung | $2{,}6\,\text{W/m}^2$ | **$1{,}8^\circ\text{C}$** ($2^\circ$-Ziel) |
| **SSP2-4.5** | Mittlerer Weg | $4{,}5\,\text{W/m}^2$ | **$2{,}7^\circ\text{C}$** |
| **SSP3-7.0** | Regionale Rivalität | $7{,}0\,\text{W/m}^2$ | **$3{,}6^\circ\text{C}$** |
| **SSP5-8.5** | Fossile Vollgas-Entwicklung | $8{,}5\,\text{W/m}^2$ | **$4{,}4^\circ\text{C}$** |

### 4.3 Kippelemente im Erdsystem (Tipping Points)

**Kippelemente** sind Grosssysteme der Erde, die bei Überschreiten eines kritischen Temperaturschwellenwerts in einen völlig neuen, oft **irreversiblen** Zustand umschlagen (positive Rückkopplung):

- **Grönländischer & Westantarktischer Eisschild:** Vollständiges Abschmelzen würde den Meeresspiegel langfristig um mehrere Meter anheben (Eis-Albedo-Rückkopplung).
- **Permafrostböden (Arktis/Hochgebirge):** Auftauen setzt riesige Mengen $\text{CO}_2$ und $\text{CH}_4$ frei und beschleunigt die Erwärmung zusätzlich.
- **AMOC (Atlantische Umwälzströmung inkl. Golfstrom):** Süsswassereintrag durch Schmelzwasser kann die Strömung abschwächen und das europäische Klima massiv destabilisieren.
- **Amazonas-Regenwald:** Verlust von Feuchterecycling kann grosse Teile in Savanne verwandeln.
- **Warmwasser-Korallenriffe:** Häufigere Hitzewellen führen zu massiver Korallenbleiche bereits bei $+1{,}5^\circ\text{C}$.

### 4.4 Klimaprojektionen für die Schweiz: CH2018-Kernaussagen

Die Schweiz erwärmt sich aufgrund ihrer Binnenlage und des Rückgangs von Schnee und Eis (**Albedo-Effekt**) etwa **doppelt so stark** wie der globale Durchschnitt (bereits über $+2^\circ\text{C}$ seit Messbeginn 1864). Die offiziellen Szenarien **CH2018** nennen vier Kernaussagen ohne konsequenten Klimaschutz (`RCP8.5` entspricht weitgehend `SSP5-8.5`):

1. **Trockene Sommer:** Sommerniederschläge nehmen bis Mitte/Ende des Jahrhunderts deutlich ab; Verdunstung steigt. Folgen sind Niedrigwasser, Trockenstress in der Landwirtschaft und steigender Bewässerungsbedarf.
2. **Mehr Hitzetage:** Deutliche Zunahme von Hitzetagen ($\ge 30^\circ\text{C}$) und Tropennächten ($\ge 20^\circ\text{C}$), besonders in städtischen Wärmeinseln (z. B. Genf, Basel, Zürich, Tessin).
3. **Heftigere Starkniederschläge:** Wärmere Luft speichert nach der Clausius-Clapeyron-Beziehung rund **7 % mehr Wasserdampf pro Grad Erwärmung**. Kurze, intensive Gewitter, Überschwemmungen, Murgänge und Rutschungen nehmen zu.
4. **Schneearme Winter:** Die **Nullgradgrenze** steigt bis Ende Jahrhundert um mehrere hundert Meter. Im Mittelland wird Schnee zur Ausnahme; die Schneesicherheit im Wintertourismus steigt in höhere Lagen, und das Schmelzwasserdefizit im Sommer verschärft sich.

> [!info] Bedeutung für den Alpenraum
> Durch das Auftauen von hochalpinem **Permafrost** und den massiven Gletscherrückgang verlieren steile Felswände ihre «Kittung». Steinschlag, Felsstürze und Gletscherseeausbrüche (GLOFs) nehmen zu und erfordern neue Schutzbauten und Gefahrenkarten.

---

## Übungsaufgaben

Bearbeite die folgenden 12 Aufgaben progressiv von *Leicht* bis *Prüfungsniveau*. Versuche jede Antwort zuerst selbstständig zu formulieren, bevor du die Musterlösung aufklappst.

> [!question] Aufgabe 1 (Leicht – Bodenkunde)
> Erkläre den Unterschied zwischen **Bodenart** und **Bodentyp** anhand je eines konkreten Beispiels aus der Schweiz.

> [!success]- Lösung anzeigen
> Die **Bodenart** beschreibt ausschliesslich die **Körnung** (prozentuale Verteilung von Sand, Schluff und Ton) des Feinbodens, z. B. *sandiger Lehm*.
> Der **Bodentyp** bezeichnet den gesamten Entwicklungszustand des Bodenprofils mit seiner charakteristischen Horizontfolge, z. B. *Braunerde* (`Ah–Bv–C`) im Mittelland oder *Rendzina* (`Ah–C`) im Jura.

> [!question] Aufgabe 2 (Leicht – Bodenhorizonte)
> Ordne den folgenden Kurzbeschreibungen den korrekten Bodenhorizont-Buchstaben zu:
> (a) Unverwittertes Ausgangsgestein
> (b) Gebleichter Auswaschungshorizont unter Rohhumus
> (c) Dauerhaft wassererfüllter, grau-bläulicher Grundwasserhorizont
> (d) Humoser, mineralischer Oberboden

> [!success]- Lösung anzeigen
> (a) **C**-Horizont
> (b) **E**-Horizont (auch `Ae`)
> (c) **G**-Horizont (genauer `Gr`, Reduktionshorizont)
> (d) **A**-Horizont (genauer `Ah`)

> [!question] Aufgabe 3 (Leicht – Geologie Schweiz)
> Nenne die drei geologischen Grossräume der Schweiz und ordne jedem Raum je ein typisches Gestein sowie eine charakteristische Landschaftsform zu.

> [!success]- Lösung anzeigen
> 1. **Jura:** Kalkstein / Mergel; z. B. Klus, Antiklinale, Karstmulde.
> 2. **Mittelland:** Molasse (Sandstein, Nagelfluh) / Quartärschotter; z. B. Drumlin, Moränenwall, Molassehügel.
> 3. **Alpen:** Granit/Gneis (Kristallin), Kalk, Bündnerschiefer; z. B. Trogtal, Horn/Pyramide, Grat.

> [!question] Aufgabe 4 (Leicht – Massstab)
> Auf einer Wanderkarte im Massstab $1:25\,000$ misst eine Wegstrecke genau $6{,}4\,\text{cm}$. Wie lang ist die tatsächliche Horizontaldistanz in Kilometern?

> [!success]- Lösung anzeigen
> $$D_{\text{Natur}} = 6{,}4\,\text{cm} \cdot 25\,000 = 160\,000\,\text{cm} = 1600\,\text{m} = 1{,}6\,\text{km}$$

> [!question] Aufgabe 5 (Mittel – pH & Basensättigung)
> Ein Waldboden im Jura weist eine $\text{KAK}_{\text{eff}}$ von $25\,\text{cmol}_c/\text{kg}$ auf. Die Summe der basischen Kationen ($\text{Ca}^{2+}, \text{Mg}^{2+}, \text{K}^+, \text{Na}^+$) beträgt $20\,\text{cmol}_c/\text{kg}$. Der pH-Wert liegt bei $7{,}0$. In einem Fichtenforst daneben beträgt der pH-Wert $5{,}0$.
> (a) Berechne die Basensättigung des Jurabodens.
> (b) Um welchen Faktor ist die $\text{H}^+$-Ionenkonzentration im Fichtenforst höher als im Juraboden?

> [!success]- Lösung anzeigen
> (a) $\text{BS} = \frac{20}{25} \cdot 100\,\% = \mathbf{80\,\%}$ (hohe Basensättigung, gut gepuffert).
> (b) Da der pH-Wert logarithmisch definiert ist ($\text{pH} = -\log_{10} a(\text{H}^+)$), entspricht $\Delta \text{pH} = 2$ einem Faktor von $10^2 = \mathbf{100}$. Die Säurekonzentration ist im Fichtenforst 100-mal höher.

> [!question] Aufgabe 6 (Mittel – Flächenmassstab)
> Ein See bedeckt auf einer Schweizer Landeskarte im Massstab $1:100\,000$ eine Fläche von $4{,}5\,\text{cm}^2$. Berechne die wirkliche Seefläche in $\text{km}^2$ und in Hektaren ($\text{ha}$).

> [!success]- Lösung anzeigen
> $$1\,\text{cm} \triangleq 100\,000\,\text{cm} = 1\,\text{km} \implies 1\,\text{cm}^2 \triangleq 1\,\text{km}^2$$
> Also gilt:
> $$A_{\text{Natur}} = 4{,}5\,\text{cm}^2 \cdot 1\,\text{km}^2/\text{cm}^2 = \mathbf{4{,}5\,\text{km}^2} = \mathbf{450\,\text{ha}}$$

> [!question] Aufgabe 7 (Mittel – Steigung & Überhöhung)
> Zwischen einer Talstation ($1200\,\text{m ü. M.}$) und einer Bergstation ($1800\,\text{m ü. M.}$) beträgt die Kartenstrecke im Massstab $1:50\,000$ genau $5\,\text{cm}$.
> (a) Berechne die durchschnittliche Steigung in Prozent und den Steigungswinkel in Grad.
> (b) Ein Schüler zeichnet ein Profil im Höhenmassstab $1:10\,000$ und Längenmassstab $1:50\,000$. Wie gross ist die Überhöhung?

> [!success]- Lösung anzeigen
> (a) Horizontaldistanz $d = 5\,\text{cm} \cdot 50\,000 = 250\,000\,\text{cm} = 2500\,\text{m}$. Höhenunterschied $\Delta h = 600\,\text{m}$.
> $$\text{Steigung} = \frac{600}{2500} \cdot 100\,\% = \mathbf{24\,\%}, \qquad \alpha = \arctan(0{,}24) \approx \mathbf{13{,}5^\circ}$$
> (b) Überhöhung $\ddot{U} = \frac{50\,000}{10\,000} = \mathbf{5}$-fach.

> [!question] Aufgabe 8 (Mittel – Geologie Jura)
> Erkläre den geologischen Unterschied zwischen dem **Faltenjura** und dem **Tafeljura** und nenne die Gesteinsschicht, welche die Abscherung im Jura überhaupt ermöglichte.

> [!success]- Lösung anzeigen
> Im **Faltenjura** wurden die jurassischen Kalkschichten durch den Fernschub der Alpen in parallele Antiklinalen und Synklinalen gefaltet. Im **Tafeljura** hingegen liess der Druck nach, sodass die Schichten weitgehend flach liegen bleiben und nur durch Brüche in Schollen zerlegt sind. Die Abscherung wurde durch weiche, plastische **Trias-Evaporite (Salz- und Gipsschichten)** im Untergrund ermöglicht, die als Schmierschicht wirkten.

> [!question] Aufgabe 9 (Prüfungsniveau – Bodentypen & Nutzung)
> Vergleiche **Braunerde**, **Podsol** und **Ferralsol** bezüglich Nährstoffspeicherung und Ackerbaueignung (inkl. KAK bzw. Nährstoffkreislauf).

> [!success]- Lösung anzeigen
> - **Braunerde:** Mittlerer pH ($5-7$), hohe KAK und gute Basensättigung im `Bv`-/`Ah`-Horizont; sehr gut für Ackerbau.
> - **Podsol:** Stark versauert ($\text{pH}<4{,}5$), Auswaschung im `E`-Horizont, Ortstein (`Bh`/`Bs`), Al-Toxizität; ungeeignet für Ackerbau.
> - **Ferralsol:** Stark verwittert, geringe KAK (Oxide/Kaolinit). Nährstoffe stecken fast nur in der lebenden Biomasse (*geschlossener Kreislauf*); nach Rodung rascher Ertragsverlust.

> [!question] Aufgabe 10 (Prüfungsniveau – Thematische Karten & Manipulation)
> Eine Zeitung veröffentlicht eine Weltkarte, in der alle Länder nach ihrem **absoluten** jährlichen $\text{CO}_2$-Ausstoss in Abstufungen von Hellgelb bis Dunkelrot eingefärbt werden (Choroplethenkarte).
> (a) Warum ist diese Darstellungsform kartografisch fehlerhaft?
> (b) Welche beiden alternativen Kartentypen wären fachlich korrekt?

> [!success]- Lösung anzeigen
> (a) Eine **Choroplethenkarte** darf ausschliesslich **relative Werte** (z. B. $\text{CO}_2$ pro Kopf oder pro $\text{km}^2$) zeigen. Bei absoluten Werten dominieren flächenmässig riesige Staaten (z. B. Russland, Kanada, USA) visuell stark und verzerren den Vergleich gegenüber kleinen, aber dicht besiedelten oder emissionsstarken Ländern.
> (b) Korrekte Alternativen wären eine **Diagrammkarte** (z. B. proportionale Kreise/Balken für absolute Mengen) oder ein **Flächenkartogramm (Anamorphose)**, das die Länderfläche proportional zum Ausstoss skaliert.

> [!question] Aufgabe 11 (Prüfungsniveau – $\text{CO}_2$-Äquivalente & SSP)
> Ein Landwirtschaftsbetrieb stösst jährlich $12\,\text{t}$ $\text{CO}_2$ und $1{,}5\,\text{t}$ Methan ($\text{CH}_4$, biogen, $\text{GWP}_{100} = 28$) aus.
> (a) Berechne die Gesamtemissionen in Tonnen $\text{CO}_2\text{e}$.
> (b) Ordne den Begriff *Strahlungsantrieb* im Kontext des Szenarios `SSP2-4.5` korrekt ein.

> [!success]- Lösung anzeigen
> (a) $\text{CO}_2\text{e}_{\text{CH}_4} = 1{,}5\,\text{t} \cdot 28 = 42\,\text{t}$. Gesamtemissionen: $12\,\text{t} + 42\,\text{t} = \mathbf{54\,\text{t}\,\text{CO}_2\text{e}}$.
> (b) In `SSP2-4.5` bedeutet die Zahl **$4{,}5$**, dass die anthropogenen Treibhausgase und Aerosole im Jahr 2100 gegenüber der vorindustriellen Zeit (1750) einen zusätzlichen Netto-**Strahlungsantrieb von $+4{,}5\,\text{W/m}^2$** erzeugen. Dies entspricht laut IPCC AR6 einer globalen Erwärmung von rund **$2{,}7^\circ\text{C}$**.

> [!question] Aufgabe 12 (Prüfungsniveau – CH2018 & Fallbeispiel Alpen)
> Eine Schweizer Berggemeinde (1600 m ü. M.) plant eine neue Sesselbahn mit Kunstschnee für 30 Jahre. Bewerte das Projekt anhand von drei **CH2018-Kernaussagen**.

> [!success]- Lösung anzeigen
> 1. **Schneearme Winter / Nullgradgrenze:** Weniger Naturschnee und weniger Frosttage für Beschneiung erhöhen das finanzielle Risiko.
> 2. **Trockene Sommer:** Geringere Wasserreserven (Schmelzwasserdefizit) erzeugen Nutzungskonflikte mit Wasserkraft und Ökologie.
> 3. **Permafrost & Naturgefahren:** Auftauender Permafrost destabilisiert Mastenfundamente in Steilhängen und steigert Steinschlag-/Murgangrisiken.

---

## Active Recall (Selbsttest)

Nutze diese Karten für Spaced Repetition (`Frage :: Antwort`).

#flashcards

**Was unterscheidet die Bodenart vom Bodentyp?** :: Die Bodenart beschreibt die Körnung (Sand, Schluff, Ton), der Bodentyp den gesamten Entwicklungszustand des Bodenprofils mit seiner Horizontfolge.
**Welche drei Korngrössenfraktionen bilden den Feinboden ($\le 2\,\text{mm}$)?** :: Sand ($0{,}063 - 2\,\text{mm}$), Schluff ($0{,}002 - 0{,}063\,\text{mm}$) und Ton ($< 0{,}002\,\text{mm}$).
**Wie lautet die diagnostische Horizontfolge einer Braunerde?** :: `Ah – Bv – C`.
**Welche Horizontfolge kennzeichnet einen typischen Podsol?** :: `O – Ah – E – Bh/Bs – C` (mit ausgeprägtem gebleichtem `E`-Auswaschungshorizont).
**Was bezeichnet der Buchstabe `G` bzw. `S` im Bodenprofil?** :: `G` steht für einen dauerhaft durch Grundwasser geprägten Horizont (`Go`/`Gr`), `S` für einen durch Stauwasser geprägten Horizont (`Sw`/`Sd`).
**Nenne die sechs bodenbildenden Faktoren nach Dokuchaev und Jenny.** :: Ausgangsgestein, Klima, Relief, Lebewesen (Organismen), Zeit und Mensch.
**Warum ist ein tropischer Ferralsol trotz üppigem Regenwald nährstoffarm?** :: Wegen der extremen Verwitterung dominieren Oxide und wenig effektive Tonminerale (geringe KAK); fast alle Nährstoffe stecken in der lebenden Biomasse.
**Wie nennt man die verkitteten Flussschotter im Schweizer Mittelland?** :: Nagelfluh (Konglomerat).
**Wie heisst die grosse tektonische Störungszone zwischen Südalpin und dem restlichen Alpenkörper?** :: Insubrische Linie.
**Zu welchen zwei tektonischen Decken gehört das Matterhorn?** :: Sockel: Penninikum; markante Spitze: Ostalpin (Dent-Blanche-Decke).
**Worin unterscheiden sich Faltenjura und Tafeljura strukturell?** :: Im Faltenjura sind die Kalkschichten über Trias-Evaporiten in parallele Antiklinalen und Synklinalen gefaltet; im Tafeljura liegen sie weitgehend flach und sind von Brüchen durchsetzt.
**Wie nennt man vom Gletscher verfrachtete, ortsfremde Felsblöcke im Mittelland?** :: Findlinge (Erratiker).
**Wo liegt der Referenzpunkt `E 2'600'000 / N 1'200'000` im System LV95?** :: Bei der ehemaligen Sternwarte in Bern.
**Welcher Fläche in der Natur entspricht $1\,\text{cm}^2$ auf einer Karte im Massstab $1:50\,000$?** :: $(0{,}5\,\text{km})^2 = 0{,}25\,\text{km}^2 = 25\,\text{ha}$.
**Welches Skalenverhältnis gilt im Walter-Lieth-Klimadiagramm unter $100\,\text{mm}$ Niederschlag?** :: $1:2$ ($10^\circ\text{C}$ entsprechen $20\,\text{mm}$ Niederschlag).
**Warum dürfen in Choroplethenkarten keine absoluten Werte dargestellt werden?** :: Weil unterschiedlich grosse Flächen die visuelle Wahrnehmung verzerren; zulässig sind nur relative (flächenbezogene oder pro-Kopf-)Werte.
**Wie berechnet man den Überhöhungsfaktor eines Reliefprofils?** :: $\ddot{U} = \frac{M_{\text{Länge}}}{M_{\text{Höhe}}}$.
**Was bedeutet die Zahl `4.5` im IPCC-AR6-Szenario `SSP2-4.5`?** :: Einen zusätzlichen anthropogenen Strahlungsantrieb von $+4{,}5\,\text{W/m}^2$ im Jahr 2100 gegenüber vorindustrieller Zeit.
**Wie lautet das ungefähre $\text{GWP}_{100}$ von Methan ($\text{CH}_4$) laut IPCC AR6?** :: Rund $28$ (für biogenes $\text{CH}_4$; fossil ca. $29{,}8$).
**Nenne die vier Kernaussagen der Schweizer Klimaszenarien CH2018.** :: Trockene Sommer, mehr Hitzetage, heftigere Starkniederschläge und schneearme Winter.
