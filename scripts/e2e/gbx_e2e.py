#!/usr/bin/env python3
"""End-to-end test of the GBX interface in a browser (Playwright).

Start the dev server first, from the repository root, with the example data:
  cargo build --release -p locus-dev && (cd ui && npm run build)
  target/release/locus-dev --port 7878 testdata/example/example_genome.gbk \
      $(for s in control_1 control_2 control_3 heat_1 heat_2 heat_3; do echo --bam testdata/example/$s.bam; done)
then:  python3 scripts/e2e/gbx_e2e.py [--size 2560x1440] [--out /tmp/gbx_e2e]

Every step uses a real function of the interface; the script reports PASS/FAIL
per step, page errors and console errors, and saves a screenshot of failures.
"""
import argparse, json, os, re, sys, time, traceback
from playwright.sync_api import sync_playwright, expect

ap = argparse.ArgumentParser()
ap.add_argument('--url', default='http://127.0.0.1:7878/')
ap.add_argument('--size', default='1920x1080')
ap.add_argument('--out', default='/tmp/gbx_e2e')
ap.add_argument('--only', default='', help='run only the first step and the steps whose name contains this text')
args = ap.parse_args()
W, H = map(int, args.size.split('x'))
EX = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'testdata', 'example')
os.makedirs(args.out, exist_ok=True)
results, errors = [], []


def run(pg, name, fn):
    if args.only and results and not any(x in name for x in args.only.split("|")):
        return
    t0 = time.time()
    try:
        fn()
        results.append((name, 'PASS', ''))
    except Exception as e:  # noqa: BLE001
        msg = str(e).split('\n')[0][:200]
        results.append((name, 'FAIL', msg))
        pg.screenshot(path=os.path.join(args.out, f'FAIL_{len(results):02d}_{re.sub(r"[^a-z0-9]+", "_", name.lower())}.png'))
        traceback.print_exc(limit=3)
    print(f'{results[-1][1]}  {name}  ({time.time() - t0:.1f}s) {results[-1][2]}', flush=True)


def tab(pg, label):
    # a menu left open by an earlier step may cover the tabs on small screens
    if pg.locator('.record-head .menu[role=dialog]').count():
        pg.keyboard.press('Escape'); pg.wait_for_timeout(150)
        if pg.locator('.record-head .menu[role=dialog]').count():
            pg.mouse.click(5, 400); pg.wait_for_timeout(150)
    # the tabs are in four groups: open the group that holds this one
    if pg.locator('.scroll-tabs button', has_text=label).count() == 0:
        for g in range(pg.locator('.tabs .groups button').count()):
            pg.locator('.tabs .groups button').nth(g).click(); pg.wait_for_timeout(150)
            if pg.locator('.scroll-tabs button', has_text=label).count():
                break
    pg.locator('.scroll-tabs button', has_text=label).first.click()
    pg.wait_for_timeout(600)


with sync_playwright() as p:
    b = p.chromium.launch()
    ctx = b.new_context(viewport={'width': W, 'height': H}, screen={'width': W, 'height': H}, accept_downloads=True, permissions=['clipboard-read', 'clipboard-write'])
    pg = ctx.new_page()
    pg.on('pageerror', lambda e: errors.append(f'pageerror: {e}'))
    pg.on('console', lambda m: m.type == 'error' and errors.append(f'console: {m.text}'))
    settings = {'theme': 'light'}
    pg.add_init_script(f"localStorage.setItem('gbx.settings', JSON.stringify({json.dumps(settings)})); localStorage.setItem('gbx.tourDone', '1')")
    pg.goto(args.url)
    pg.wait_for_timeout(2500)
    status = lambda: pg.locator('footer.status').inner_text()

    def opened():
        expect(pg.locator('.record-head strong').first).to_contain_text('NZ_TSY')
        assert 'example_genome.gbk' in status()
    run(pg, 'genome and BAMs loaded', opened)

    def tour():
        pg.keyboard.press('Control+k'); pg.wait_for_timeout(300)
        pg.keyboard.type('guided tour'); pg.wait_for_timeout(300); pg.keyboard.press('Enter'); pg.wait_for_timeout(600)
        count = pg.locator('.bubble .count').inner_text()
        n = int(count.split('/')[1])
        assert n >= 6, count
        for _ in range(n):
            pg.locator('.bubble button.primary').click(); pg.wait_for_timeout(250)
        assert pg.locator('.bubble').count() == 0
    run(pg, 'guided tour: every step and close', tour)

    def legend():
        pg.get_by_role('button', name=re.compile('Colours')).click(); pg.wait_for_timeout(300)
        box = pg.locator('.legend-menu')
        assert 'CDS' in box.inner_text()
        box.get_by_label(re.compile('misc_feature')).uncheck(); pg.wait_for_timeout(300)
        box.get_by_label(re.compile('misc_feature')).check(); pg.keyboard.press('Escape')
    run(pg, 'colour legend menu hides and shows a feature type', legend)

    def search_gene():
        box = pg.locator('header input[type=search]').first
        box.fill('groEL'); pg.wait_for_timeout(700); pg.keyboard.press('Enter'); pg.wait_for_timeout(1200)
        expect(pg.locator('aside').filter(has_text='chaperonin').first).to_be_visible()
    run(pg, 'search a gene and open its details', search_gene)

    def dna_search():
        box = pg.locator('header input[type=search]').first
        box.fill('CTTCCAAGGAGACGAGATAT'); pg.wait_for_timeout(900)
        txt = pg.locator('[data-tour=search] .results').inner_text()
        assert '1 exact match' in txt, txt[:200]
        pg.keyboard.press('Enter'); pg.wait_for_timeout(900)
        assert 'Selection' in status() or 'GC' in pg.locator('aside').first.inner_text()
    run(pg, 'search box finds a DNA sequence', dna_search)

    def history_back():
        pg.get_by_role('button', name='All', exact=True).click(); pg.wait_for_timeout(300)
        pg.get_by_role('button', name='Back', exact=True).click(); pg.wait_for_timeout(500)
        v = [x for x in status().split('\n') if x.startswith('View')][0]
        assert '60.7 kb' not in v, v
        box = pg.locator('header input[type=search]').first
        box.fill('groEL'); pg.wait_for_timeout(700); pg.keyboard.press('Enter'); pg.wait_for_timeout(1200)
    run(pg, 'Back returns to the previous view right away', history_back)

    def detail_buttons():
        aside = pg.locator('aside').filter(has_text='chaperonin').first
        aside.get_by_role('button', name='Copy protein').click(); pg.wait_for_timeout(300)
        clip = pg.evaluate('navigator.clipboard.readText()')
        assert clip.startswith('>') and len(clip) > 100, clip[:80]
        aside.get_by_role('button', name='Next ›').click(); pg.wait_for_timeout(800)
        aside2 = pg.locator('aside').first
        aside2.get_by_role('button', name='‹ Previous').click(); pg.wait_for_timeout(800)
    run(pg, 'copy protein, next/previous feature', detail_buttons)

    def coordinates():
        pg.keyboard.press('Control+k'); pg.wait_for_timeout(400)
        pg.keyboard.type('copy locus'); pg.wait_for_timeout(300); pg.keyboard.press('Enter'); pg.wait_for_timeout(400)
        clip = pg.evaluate('navigator.clipboard.readText()')
        assert re.match(r'^NZ_TSY010000001:\d+-\d+$', clip), clip
    run(pg, 'analysis finder: copy locus coordinates', coordinates)

    def palette_esc():
        pg.keyboard.press('Control+k'); pg.wait_for_timeout(300)
        assert pg.locator('dialog[open]').count() == 1
        pg.keyboard.press('Escape'); pg.wait_for_timeout(300)
        assert pg.locator('dialog[open]').count() == 0
    run(pg, 'analysis finder opens and closes with Esc', palette_esc)

    def expression():
        tab(pg, 'Gene expression')
        sel = pg.locator('#gbx-analysis-pane select').filter(has_text='CPM').first
        for unit in ['tpm', 'rpkm', 'raw', 'cpm']:
            sel.select_option(value=unit); pg.wait_for_timeout(300)
        n = pg.locator('#gbx-analysis-pane .row').count() + pg.locator('#gbx-analysis-pane tbody tr').count()
        assert n > 10, n
    run(pg, 'gene expression: switch units', expression)

    def de():
        tab(pg, 'Differential expression'); pg.wait_for_timeout(1500)
        txt = pg.locator('section.de').inner_text()
        m = re.search(r'(\d+) genes? higher and (\d+) genes? lower', txt)
        assert m and int(m.group(1)) + int(m.group(2)) >= 8, txt[:200]
        for mode in ['MA plot', 'Heatmap', 'Volcano']:
            pg.locator('section.de').get_by_role('tab', name=mode, exact=True).click(); pg.wait_for_timeout(400)
        with pg.expect_download() as d:
            pg.locator('section.de').get_by_role('button', name='Save as Excel').click()
        import openpyxl
        wb = openpyxl.load_workbook(open(d.value.path(), 'rb'))
        assert wb.sheetnames == ['Differential expression', 'Settings'] and wb.active.max_row > 40, wb.sheetnames
    run(pg, 'differential expression: result, plots, Excel export', de)

    def novel():
        tab(pg, 'Unannotated transcripts'); pg.wait_for_timeout(1500)
        n = pg.locator('section.nv tbody tr').count()
        assert n >= 4, n
        pg.locator('section.nv tbody tr').first.click(); pg.wait_for_timeout(600)
    run(pg, 'unannotated transcripts found and selectable', novel)

    def gmap():
        tab(pg, 'Genome map'); pg.wait_for_timeout(300)
        pg.locator('section.mp select').first.select_option(index=0); pg.wait_for_timeout(1200)
        assert pg.locator('section.mp svg path').count() > 30, pg.locator('section.mp svg path').count()
        assert 'This sequence' in pg.locator('section.mp').inner_text()
        box = pg.locator('section.mp svg').first.bounding_box()
        pg.mouse.click(box['x'] + box['width'] * 0.5, box['y'] + box['height'] * 0.08); pg.wait_for_timeout(600)
    run(pg, 'genome map draws, summary, click to navigate', gmap)

    def codons():
        tab(pg, 'Codons & ORFs'); pg.wait_for_timeout(1500)
        sec = pg.locator('#gbx-analysis-pane')
        for sub in ['Codon table', 'Plot', 'Unannotated ORFs', 'Codon use per gene']:
            sec.get_by_role('tab', name=sub, exact=True).click(); pg.wait_for_timeout(900)
        assert 'CAI' in sec.inner_text()
    run(pg, 'codon usage and ORF sub-tabs', codons)

    def regulation():
        tab(pg, 'Operons & regulation'); pg.wait_for_timeout(2000)
        sec = pg.locator('#gbx-analysis-pane')
        for sub in ['Operons', 'Promoters', 'Ribosome binding sites', 'Terminators', 'Motif search']:
            sec.locator('[role=tablist] [role=tab]', has_text=re.compile('^' + sub)).last.click(); pg.wait_for_timeout(600)
        sec.locator('input[type=text], input:not([type])').first.fill('TTGACA'); pg.wait_for_timeout(200)
        sec.get_by_role('button', name=re.compile('^Search')).click(); pg.wait_for_timeout(1500)
        assert re.search(r'\d+ (match|hit)', sec.inner_text()), sec.inner_text()[:300]
    run(pg, 'regulation sub-tabs and motif search', regulation)

    def variants():
        tab(pg, 'Variants')
        pg.locator('input[type=file]').first.set_input_files(os.path.join(EX, 'example_variants.vcf')); pg.wait_for_timeout(1500)
        tab(pg, 'Variants'); pg.wait_for_timeout(800)
        txt = pg.locator('#gbx-analysis-pane').inner_text()
        assert 'missense' in txt and 'frameshift' in txt, txt[:300]
        pg.locator('#gbx-analysis-pane tbody tr').first.click(); pg.wait_for_timeout(800)
    run(pg, 'VCF loaded, effects listed, row opens locus', variants)

    def tracks():
        for f in ['example_regions.bed', 'example_signal.bedgraph']:
            pg.locator('input[type=file]').first.set_input_files(os.path.join(EX, f)); pg.wait_for_timeout(1200)
        pg.get_by_role('button', name='Tracks ▾').click(); pg.wait_for_timeout(400)
        menu = pg.locator('.menu').first
        assert 'example_signal.bedgraph' in menu.inner_text()
        menu.get_by_label('GC skew', exact=True).check(); pg.wait_for_timeout(300)
        menu.get_by_label('GC skew', exact=True).uncheck()
        pg.keyboard.press('Escape'); pg.mouse.click(5, H - 5); pg.wait_for_timeout(300)
    run(pg, 'BED and bedGraph tracks, Tracks menu', tracks)

    def qc():
        tab(pg, 'Sample QC'); pg.wait_for_timeout(1000)
        sec = pg.locator('section.qc')
        assert 'healthy' in sec.inner_text() or 'look' in sec.inner_text()
        sec.locator('summary', has_text='BAM reference audit').click(position={'x': 20, 'y': 8}); pg.wait_for_timeout(500)
        assert 'Exact' in sec.inner_text() or 'exact' in sec.inner_text()
    run(pg, 'sample QC and BAM reference audit', qc)

    def notebook():
        pg.locator('header input[type=search]').first.fill('sdhA'); pg.wait_for_timeout(600); pg.keyboard.press('Enter'); pg.wait_for_timeout(1000)
        tab(pg, 'Notebook')
        sec = pg.locator('#gbx-analysis-pane')
        sec.get_by_role('button', name='New note at current locus').click(); pg.wait_for_timeout(400)
        sec.get_by_label('Title').fill('sdhA check')
        sec.get_by_label('Observation').fill('Line one\nLine two')
        sec.get_by_role('button', name='Record note').click(); pg.wait_for_timeout(500)
        with pg.expect_download() as d:
            sec.get_by_role('button', name='Share filtered JSON').click()
        data = json.load(open(d.value.path()))
        assert 'Line one\nLine two' in json.dumps(data, ensure_ascii=False).replace('\\n', '\n'), data
        sec.locator('input[type=file]').set_input_files(d.value.path()); pg.wait_for_timeout(800)
        assert 'duplicate' in status().lower() or 'skipped' in status().lower() or 'already' in status().lower(), status()
    run(pg, 'notebook: record, share JSON, re-import as duplicate', notebook)

    def bookmarks_compare():
        bm = pg.get_by_role('button', name=re.compile('^Bookmarks'))
        for q in ['groEL', 'rpoB']:
            pg.locator('header input[type=search]').first.fill(q); pg.wait_for_timeout(600); pg.keyboard.press('Enter'); pg.wait_for_timeout(900)
            bm.click(); pg.wait_for_timeout(300)
            pg.get_by_label('Bookmark name').fill(q); pg.keyboard.press('Enter'); pg.wait_for_timeout(300)
            pg.keyboard.press('Escape'); pg.wait_for_timeout(200)
        tab(pg, 'Compare loci')
        sec = pg.locator('#gbx-analysis-pane')
        sels = sec.locator('select')
        sels.nth(0).select_option(index=1); sels.nth(1).select_option(index=2); pg.wait_for_timeout(300)
        sec.get_by_role('button', name='Compare', exact=True).click(); pg.wait_for_timeout(1500)
        assert sec.locator('svg').count() >= 1 or 'GC' in sec.inner_text()
    run(pg, 'bookmarks and compare loci', bookmarks_compare)

    def overview():
        tab(pg, 'Overview')
        txt = pg.locator('#gbx-analysis-pane').inner_text()
        assert '6/6 scans ready' in txt and 'Recent bookmarks · 2' in txt, txt[:300]
    run(pg, 'project overview reflects the session', overview)

    def contigs():
        tab(pg, 'Contigs')
        pg.locator('#gbx-analysis-pane tbody tr').nth(1).click(); pg.wait_for_timeout(800)
        expect(pg.locator('.record-head strong').first).to_contain_text('NZ_TSY010000002')
        pg.locator('#gbx-analysis-pane tbody tr').nth(0).click(); pg.wait_for_timeout(800)
    run(pg, 'contig table switches contig', contigs)

    def region_primers():
        pg.locator('header input[type=search]').first.fill('NZ_TSY010000001:9001-11000'); pg.wait_for_timeout(500); pg.keyboard.press('Enter'); pg.wait_for_timeout(1200)
        cv = pg.locator('.tv canvas').first.bounding_box()
        y = cv['y'] + 120
        pg.keyboard.down('Shift')
        pg.mouse.move(cv['x'] + cv['width'] * 0.5, y); pg.mouse.down()
        pg.mouse.move(cv['x'] + cv['width'] * 0.65, y, steps=8); pg.mouse.up()
        pg.keyboard.up('Shift'); pg.wait_for_timeout(1000)
        aside = pg.locator('aside').first
        assert 'GC' in aside.inner_text(), aside.inner_text()[:200]
        pg.keyboard.press('Control+k'); pg.keyboard.type('primer'); pg.keyboard.press('Enter'); pg.wait_for_timeout(1500)
        txt = pg.locator('aside').first.inner_text()
        assert 'Tm' in txt or 'primer' in txt.lower(), txt[:300]
    run(pg, 'region selection and qPCR primers', region_primers)

    def edit_feature():
        aside = pg.locator('aside').first
        aside.get_by_role('button', name='Add feature here').click(); pg.wait_for_timeout(400)
        aside.get_by_role('button', name='Add feature', exact=True).click(); pg.wait_for_timeout(1200)
        assert 'unsaved' in pg.locator('body').inner_text().lower() or 'added' in status().lower(), status()
        pg.keyboard.press('Control+k'); pg.keyboard.type('genbank'); 
        with pg.expect_download() as d:
            pg.keyboard.press('Enter')
        gb = open(d.value.path()).read()
        assert gb.startswith('LOCUS') and gb.count('     misc_feature') + gb.count('     gene') >= 1, gb[:120]
    run(pg, 'add a feature and save annotation as GenBank', edit_feature)

    def project():
        with pg.expect_download() as d:
            pg.keyboard.press('Control+s')
        proj = json.load(open(d.value.path()))
        assert proj.get('notes') and proj.get('bookmarks'), list(proj)
        json.dump(proj, open(os.path.join(args.out, 'session.gbx'), 'w'))
    run(pg, 'save project (.gbx) with notes and bookmarks', project)

    def reopen():
        pg.once('dialog', lambda d: d.accept())
        pg.locator('input[type=file]').first.set_input_files(os.path.join(args.out, 'session.gbx')); pg.wait_for_timeout(4000)
        tab(pg, 'Overview')
        txt = pg.locator('#gbx-analysis-pane').inner_text()
        assert 'Recent bookmarks · 2' in txt, txt[:300]
        tab(pg, 'Notebook')
        assert 'sdhA check' in pg.locator('#gbx-analysis-pane').inner_text()
    run(pg, 'reopen the saved project: bookmarks and notes restored', reopen)

    def gene_list():
        tab(pg, 'Genes')
        gl = pg.locator('section[aria-label="Gene list"]')
        rows = gl.locator('.row')
        assert rows.count() > 5, rows.count()
        head = gl.locator('.head').inner_text()
        assert 'Locus tag' in head and 'Product' in head, head
        # a short filtered list, so every row is on screen
        gl.locator('input[type=search]').fill('ribosomal protein'); pg.wait_for_timeout(300)
        rows.nth(0).click(); pg.wait_for_timeout(300)
        rows.nth(2).click(modifiers=['ControlOrMeta']); pg.wait_for_timeout(300)
        bar = gl.locator('.selbar')
        assert '2 selected' in bar.inner_text(), bar.inner_text()
        with pg.expect_download() as d:
            bar.get_by_role('button', name='DNA FASTA', exact=True).click()
        fa = open(d.value.path()).read()
        assert fa.count('>') == 2 and set(fa.replace('\n', '').split(']')[-1]) <= set('ACGTN'), fa[:200]
        rows.nth(0).click(button='right'); pg.wait_for_timeout(300)
        menu = pg.locator('[role=menu][aria-label="Selected features"]')
        assert '2 selected features' in menu.inner_text(), menu.inner_text()
        with pg.expect_download() as d:
            menu.get_by_role('menuitem', name='Save protein FASTA…').click()
        faa = open(d.value.path()).read()
        assert faa.startswith('>') and faa.count('>') >= 1, faa[:200]
        gl.locator('input[type=search]').fill('hypothetical'); pg.wait_for_timeout(300)
        n = rows.count()
        rows.nth(0).click(); pg.keyboard.press('ControlOrMeta+a'); pg.wait_for_timeout(200)
        assert 'selected' in bar.inner_text()
        pg.keyboard.press('Escape'); pg.wait_for_timeout(200)
        gl.locator('input[type=search]').fill(''); pg.wait_for_timeout(200)
        # fold and unfold the RNA-seq coverage from the Tracks menu
        pg.get_by_role('button', name=re.compile('^Tracks')).first.click(); pg.wait_for_timeout(300)
        cb = pg.get_by_label('Show the coverage tracks')
        cb.uncheck(); pg.wait_for_timeout(500)
        folded = pg.locator('.more-below').count() == 0 or 'RNA-seq' not in pg.locator('.more-below').inner_text()
        cb.check(); pg.wait_for_timeout(300)
        pg.keyboard.press('Escape')
        assert folded
    run(pg, 'gene list: multi-select, FASTA export, fold coverage', gene_list)

    def gene_tools():
        tab(pg, 'Genes')
        gl = pg.locator('section[aria-label="Gene list"]')
        gl.locator('input[type=search]').fill(''); pg.wait_for_timeout(200)
        # select genes from a pasted list of locus tags (one unknown)
        gl.get_by_role('button', name='Select from a list…').click(); pg.wait_for_timeout(300)
        pg.locator('dialog textarea').fill('locus_tag\nTSY01_00035\nTSY01_00050\nNOT_A_GENE')
        pg.locator('dialog button.primary').click(); pg.wait_for_timeout(500)
        res = pg.locator('dialog .res').inner_text()
        assert '2 genes selected' in res and 'NOT_A_GENE' in res, res
        pg.get_by_role('button', name='Close', exact=True).click(); pg.wait_for_timeout(300)
        assert gl.locator('.row').count() == 2, 'only the selected genes are listed'
        gl.get_by_role('button', name='Next selected gene').click(); pg.wait_for_timeout(400)
        # Excel table of the selection
        with pg.expect_download() as d:
            gl.get_by_role('button', name='Table (Excel)').click()
        import openpyxl
        ws = openpyxl.load_workbook(open(d.value.path(), 'rb')).active
        assert ws.max_row == 3 and ws.cell(1, 1).value == 'Locus tag' and ws.cell(2, 18).value, [c.value for c in ws[2]][:5]
        # qPCR primers for both genes
        gl.get_by_role('button', name='Primers', exact=True).click(); pg.wait_for_timeout(2500)
        dlg = pg.locator('dialog[open]')
        assert '2 of 2 genes have a pair' in dlg.inner_text(), dlg.inner_text()[:300]
        dlg.get_by_role('button', name='Close', exact=True).click(); pg.wait_for_timeout(300)
        # similar proteins (BLAST-like) in the open genome
        gl.get_by_role('button', name='Find similar').click(); pg.wait_for_timeout(2500)
        sp = pg.locator('section[aria-label="Similar sequences"]')
        assert 'hits for' in sp.inner_text() or 'no hit' in sp.inner_text(), sp.inner_text()[:300]
        sp.get_by_label('hide the query gene itself').uncheck(); pg.wait_for_timeout(200)
        assert '100.0 %' in sp.inner_text(), 'each gene finds itself'
        sp.locator('tr.hit').first.evaluate('el => el.click()'); pg.wait_for_timeout(400)
        sp.locator('tr.hit button.tw').first.evaluate('el => el.click()'); pg.wait_for_timeout(300)
        assert 'Query ' in sp.locator('pre.aln').first.inner_text()
        sp.get_by_label('hide the query gene itself').check()
        tab(pg, 'Genes')
        gl.get_by_role('button', name='Clear selection').click(); pg.wait_for_timeout(200)
    run(pg, 'gene tools: list selection, Excel table, primers, similar sequences', gene_tools)

    def two_levels():
        # overview strip, genome view and sequence strip move together
        if pg.evaluate("innerHeight") < 860:
            tab(pg, 'Sequence')
            pg.get_by_role('button', name='Keep under the genome').click(); pg.wait_for_timeout(500)
        def state():
            t = pg.locator('.pane .bar .dim').first.inner_text().split(':')[-1].replace(',', '').split('–')
            v = re.search(r'View ([\d,]+)–([\d,]+)', pg.locator('footer.status').inner_text())
            return [int(x) for x in t], [int(x.replace(',', '')) for x in v.groups()]
        assert 'Whole sequence' in pg.locator('.overview').inner_text()
        ov = pg.locator('.overview canvas').bounding_box()
        pg.locator('button', has_text=re.compile(r'^\s*\+\s*$')).first.click(); pg.wait_for_timeout(300)
        for frac in (0.3, 0.7):
            pg.mouse.click(ov['x'] + ov['width'] * frac, ov['y'] + ov['height'] * 0.7); pg.wait_for_timeout(400)
            (a, b), (s, e) = state()
            assert s <= a and b <= e + 1, ('strip inside the view', a, b, s, e)
        cv = pg.locator('.pane canvas').bounding_box()
        pg.mouse.move(cv['x'] + 300, cv['y'] + 50)
        for _ in range(60): pg.mouse.wheel(0, 1500)
        pg.wait_for_timeout(400)
        (a2, b2), (s2, e2) = state()
        assert a2 > a and s2 > s and b2 <= e2 + 1, ('the view follows the strip', a, a2, s, s2)
        if pg.get_by_role('button', name='Move to a tab').count():
            pg.get_by_role('button', name='Move to a tab').click(); pg.wait_for_timeout(300)
        tab(pg, 'Genes')
    run(pg, 'two zoom levels move together with the overview strip', two_levels)

    def save_pdf(button, name, words, timeout=60000):
        with pg.expect_download(timeout=timeout) as d:
            button.click()
        path = os.path.join(args.out, name)
        d.value.save_as(path)
        import subprocess
        txt = subprocess.run(['pdftotext', '-layout', path, '-'], capture_output=True, text=True).stdout
        for w in words:
            assert w in txt, (name, w, txt[:300])
        return txt

    def rna_reports():
        tab(pg, 'Differential expression'); pg.wait_for_timeout(1500)
        de = pg.locator('section.de')
        save_pdf(de.get_by_role('button', name='PDF report'), 'rna_report.pdf', ['RNA-seq report', 'genes are higher', 'Size factor', 'Methods', 'Benjamini'])
        # third condition: every pair, and any difference (likelihood-ratio test)
        pg.locator('.rail').get_by_role('tab', name='Samples').click(); pg.wait_for_timeout(400)
        boxes = pg.locator('.samples input.cond')
        old = [boxes.nth(i).input_value() for i in range(boxes.count())]
        for i in (2, 5):
            boxes.nth(i).fill('third'); boxes.nth(i).press('Tab')
        pg.wait_for_timeout(1500)
        sel = de.locator('select').filter(has=pg.locator('option', has_text='all pairs'))
        sel.select_option('all'); pg.wait_for_timeout(3000)
        assert de.locator('.mx tbody button').count() == 3, de.inner_text()[:300]
        with pg.expect_download() as d:
            de.get_by_role('button', name='Save all as Excel').click()
        import openpyxl
        wb = openpyxl.load_workbook(open(d.value.path(), 'rb'))
        assert wb.sheetnames[:2] == ['Summary', 'All genes'] and len(wb.sheetnames) == 5, wb.sheetnames
        pg.screenshot(path=os.path.join(args.out, 'all_pairs.png'))
        sel.select_option('any'); pg.wait_for_timeout(1500)
        assert 'differ among the 3 conditions' in de.inner_text(), de.inner_text()[:400]
        sel.select_option('pair'); pg.wait_for_timeout(800)
        # paired samples: a batch on each replicate
        for i, c in enumerate(old):
            boxes.nth(i).fill(c); boxes.nth(i).press('Tab')
        pg.get_by_label('Samples come in batches or pairs').check(); pg.wait_for_timeout(300)
        b = pg.locator('.samples input.batch')
        for i in range(b.count()):
            b.nth(i).fill(f'day{i % 3 + 1}'); b.nth(i).press('Tab')
        pg.wait_for_timeout(1800)
        if de.get_by_role('button', name='details').count(): de.get_by_role('button', name='details').click()
        assert 'adjusted for batch' in de.inner_text(), de.inner_text()[:400]
        pg.screenshot(path=os.path.join(args.out, 'batches.png'))
        # while the batches are typed the design is briefly impossible: GBX says so (422), then recovers
        errors[:] = [e for e in errors if '422' not in e]
        pg.get_by_label('Samples come in batches or pairs').uncheck(); pg.wait_for_timeout(1200)
        de.get_by_role('tab', name='Checks').click(); pg.wait_for_timeout(400)
        assert de.locator('polyline.trend').count() == 1
        pg.screenshot(path=os.path.join(args.out, 'de_checks.png'))
        de.get_by_role('tab', name='Volcano').click(); pg.wait_for_timeout(300)
        pg.screenshot(path=os.path.join(args.out, 'de_volcano.png'))
    run(pg, 'RNA-seq: PDF report, all pairs, any difference, batches, checks', rna_reports)

    def primer_reports():
        box = pg.locator('header input[type=search]').first
        box.fill('TSY01_00140'); pg.wait_for_timeout(600); pg.keyboard.press('Enter'); pg.wait_for_timeout(1500)
        aside = pg.locator('aside').first
        aside.get_by_role('button', name='Criteria').click()
        aside.get_by_label('Purpose').select_option('probe')
        aside.get_by_role('button', name=re.compile('^Design ')).click(); pg.wait_for_timeout(4000)
        assert 'Anneal at' in aside.inner_text() and '1 product' in aside.inner_text(), aside.inner_text()[-600:]
        aside.get_by_role('button', name='Details', exact=True).first.click(); pg.wait_for_timeout(300)
        aside.get_by_text('Structures (').first.click()
        pg.locator('.primers').scroll_into_view_if_needed()
        pg.screenshot(path=os.path.join(args.out, 'primer_details.png'))
        save_pdf(pg.locator('section.primers').get_by_role('button', name='PDF report'), 'primers.pdf', ['Oligos to order', 'Probe', 'Sequence of the product', 'nearest-neighbour'])
        f, r = [pg.locator('section.primers li code').nth(i).inner_text() for i in (0, 2)]
        pg.locator('section.primers').get_by_role('button', name='Check my primers').click()
        dlg = pg.locator('dialog[open]')
        dlg.get_by_label('Forward').fill(f"5'-{f.lower()}-3'"); dlg.get_by_label('Reverse').fill(r)
        dlg.get_by_role('button', name='Check', exact=True).click(); pg.wait_for_timeout(1200)
        assert 'One product expected' in dlg.inner_text(), dlg.inner_text()[:400]
        pg.screenshot(path=os.path.join(args.out, 'check_primers.png'))
        save_pdf(dlg.get_by_role('button', name='PDF report'), 'check.pdf', ['Check of existing primers', 'Products on the genome: 1'])
        dlg.get_by_role('button', name='Close').click()
    run(pg, 'primers: probe, structures, PDF, check of existing primers', primer_reports)

    def online():
        # the servers are simulated: the test does not depend on the network
        reply = {'matches': [{'signature': {'accession': 'PF00204', 'name': 'DNA_gyraseB', 'description': 'DNA gyrase B', 'type': 'Domain', 'signatureLibraryRelease': {'library': 'PFAM', 'version': '38'}, 'entry': {'accession': 'IPR013506', 'name': 'x', 'description': 'DNA topoisomerase, type IIA, subunit B', 'type': 'Domain'}}, 'locations': [{'start': 220, 'end': 390, 'evalue': 1e-40}]},
                             {'signature': {'accession': 'cd16928', 'name': 'HATPase', 'description': None, 'type': 'Domain', 'signatureLibraryRelease': {'library': 'CDD', 'version': '3'}, 'entry': None}, 'locations': [{'start': 20, 'end': 200, 'evalue': 1e-90}]}]}
        seen = []
        def serve(route):
            u = route.request.url; seen.append(u)
            if '/matches/api/' in u: return route.fulfill(status=404, json={'detail': 'Sequence not found'}) if len(seen) == 1 else route.fulfill(json=reply)
            if u.endswith('/run'): seen.append(route.request.post_data); return route.fulfill(body='iprscan5-TEST')
            if '/status/' in u: return route.fulfill(body='FINISHED')
            return route.fulfill(json={'results': [reply]})
        pg.route('https://www.ebi.ac.uk/**', serve)
        sec = pg.locator('section.online')
        sec.get_by_role('button', name='InterPro and Pfam').click(); pg.wait_for_timeout(600)
        assert 'no stored result' in sec.inner_text(), sec.inner_text()
        sec.get_by_label('E-mail address for EMBL-EBI').fill('test@example.org')
        sec.get_by_role('button', name='Run InterProScan').click(); pg.wait_for_timeout(11500)
        assert 'PF00204' in sec.inner_text() and 'cd16928' not in sec.inner_text(), sec.inner_text()
        assert any('sequence=' in (x or '') for x in seen)
        sec.get_by_role('button', name='All databases').click()
        assert 'cd16928' in sec.inner_text()
        pg.evaluate("window.__open = []; window.open = (u) => { window.__open.push(u); return null }; 0")
        for p_ in ('blastp', 'tblastn', 'blastn', 'blastx'): sec.get_by_role('button', name=p_, exact=True).click(); pg.wait_for_timeout(150)
        urls = pg.evaluate('window.__open')
        assert len(urls) == 4 and all('blast.ncbi.nlm.nih.gov/Blast.cgi?PROGRAM=' in u and 'QUERY=' in u for u in urls), [u[:120] for u in urls]
        sec.scroll_into_view_if_needed(); pg.screenshot(path=os.path.join(args.out, 'online.png'))
        t = save_pdf(pg.locator('aside').first.get_by_role('button', name='PDF sheet'), 'gene_sheet.pdf', ['Position in the genome', 'Expression', 'Primers', 'PF00204', 'DNA of the gene'])
        pg.unroute('https://www.ebi.ac.uk/**')
        errors[:] = [e for e in errors if '404' not in e]  # the simulated 'not found' of InterPro
    run(pg, 'gene: BLAST links, protein domains, PDF sheet', online)

    def theme_switch():
        look = lambda: pg.evaluate("document.documentElement.dataset.theme")
        first = look()
        btn = pg.get_by_role('button', name='Dark look')
        btn.click(); pg.wait_for_timeout(250)
        assert look() != first, look()
        pg.screenshot(path=os.path.join(args.out, 'theme_other.png'))
        # an image saved in the dark look is still drawn with the light colours
        if look() == 'dark':
            with pg.expect_download() as d:
                pg.get_by_role('button', name='Save image').first.click()
            from PIL import Image
            im = Image.open(d.value.path()).convert('RGB')
            w, h = im.size
            px = [im.getpixel((x, 3)) for x in range(5, w - 5, max(1, w // 40))]
            assert sum(sum(p) for p in px) / (3 * len(px)) > 200, px[:5]
            assert look() == 'dark'
        pg.locator('body').click(position={'x': 5, 'y': 5})
        pg.keyboard.press('Shift+D'); pg.wait_for_timeout(250)
        assert look() == first, look()
        assert pg.evaluate("JSON.parse(localStorage.getItem('gbx.settings')).theme") == first
    run(pg, 'light / dark switch: button, Shift+D, saved images stay light', theme_switch)

    def update_check():
        # a faked GitHub answer: a newer release must show the download notice
        pg.route('https://api.github.com/**', lambda r: r.fulfill(status=200, content_type='application/json',
            body='{"tag_name":"v99.0.0","html_url":"https://github.com/CMU-unipr/GBX/releases/tag/v99.0.0","published_at":"2026-12-20T10:00:00Z"}'))
        pg.locator('button[aria-label="Settings"], button[title="Settings"]').first.click(); pg.wait_for_timeout(300)
        pg.get_by_role('button', name='Check now').click(); pg.wait_for_timeout(800)
        assert pg.get_by_text('GBX 99.0.0 is available').count() == 1
        pg.keyboard.press('Escape'); pg.wait_for_timeout(200)
        chip = pg.locator('.updchip')
        assert 'New version 99.0.0' in chip.inner_text(), chip.inner_text()
        chip.locator('.updx').click(); pg.wait_for_timeout(200)
        assert chip.count() == 0
        pg.unroute('https://api.github.com/**')
    run(pg, 'new-version check and notice', update_check)

    def image():
        pg.keyboard.press('Control+k'); pg.keyboard.type('save image')
        with pg.expect_download() as d:
            pg.keyboard.press('Enter')
        assert os.path.getsize(d.value.path()) > 50_000
    run(pg, 'save image of the view (PNG)', image)

    def guide():
        pg.keyboard.press('F1'); pg.wait_for_timeout(500)
        hc = pg.locator('.help, [aria-label*="Guide"], dialog').filter(has_text='Getting started').first
        links = pg.locator('nav button, .topics button').all()
        n = 0
        for l in links:
            if l.is_visible():
                l.click(); n += 1; pg.wait_for_timeout(60)
        assert n >= 45, n
        pg.keyboard.press('Escape')
    run(pg, 'guide: every topic opens', guide)

    def settings_scale():
        pg.get_by_role('button', name='Settings').click(); pg.wait_for_timeout(300)
        sel = pg.get_by_label('Size of text, buttons and plots')
        sel.select_option(label='150%'); pg.wait_for_timeout(500)
        z = pg.evaluate("getComputedStyle(document.documentElement).zoom")
        sel.select_option(index=0); pg.wait_for_timeout(300)
        assert str(z) in ('1.5',), z
        pg.get_by_role('button', name='Settings').click()
    run(pg, 'settings: interface size', settings_scale)

    def genome_tabs():
        # a second genome (opened through the engine, as the desktop "Open file" does), then the app reloads
        pg.evaluate("p => fetch('/api/open_path', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({path: p})})",
                    os.path.abspath('testdata/small_multi.gbk'))
        pg.wait_for_timeout(1500)
        pg.reload(); pg.wait_for_timeout(5000)
        t = pg.locator('.gtab button[role=tab]')
        assert t.count() == 2, t.all_inner_texts()
        first = pg.locator('footer.status .file').inner_text()
        t.nth(0).click(); pg.wait_for_timeout(1200)
        other = pg.locator('footer.status .file').inner_text()
        assert other != first, (first, other)
        st = pg.get_by_role('tab', name=re.compile('^Samples')).first.inner_text()
        assert '6' in st, ('the 6 samples of the example come back with its tab', st)
        t.nth(1).click(); pg.wait_for_timeout(800)
        pg.locator('.gtab').nth(1).locator('button.x').click(); pg.wait_for_timeout(1200)
        assert pg.locator('.gtab').count() == 0, 'one genome left: no tab strip'
    run(pg, 'several genomes in tabs: switch and close', genome_tabs)

    def export_all():
        pg.locator('button.toggle', has_text='Export').click(); pg.wait_for_timeout(500)
        dlg = pg.locator('dialog[open]')
        with pg.expect_download() as d:
            dlg.locator('button', has_text='All proteins').click()
        faa = os.path.join(args.out, 'all_proteins.faa'); d.value.save_as(faa)
        text = open(faa).read()
        assert text.count('>') > 20 and '*' not in text, text.count('>')
        with pg.expect_download() as d:
            dlg.locator('button', has_text='Regions before each gene').click()
        up = os.path.join(args.out, 'upstream.fna'); d.value.save_as(up)
        assert open(up).read().count('>') > 20
        with pg.expect_download() as d:
            dlg.locator('button', has_text='Annotation, GFF3').click()
        gff = os.path.join(args.out, 'annotation.gff3'); d.value.save_as(gff)
        assert open(gff).read().startswith('##gff-version 3')
        with pg.expect_download(timeout=60000) as d:
            dlg.locator('button', has_text='Genome report (PDF)').click()
        pdf = os.path.join(args.out, 'genome_report.pdf'); d.value.save_as(pdf)
        assert open(pdf, 'rb').read(5) == b'%PDF-' and os.path.getsize(pdf) > 20000
        pg.screenshot(path=os.path.join(args.out, 'export.png'))
        dlg.locator('button.primary', has_text='Close').click(); pg.wait_for_timeout(300)
    run(pg, 'export: proteins, upstream regions, GFF3, genome report', export_all)

    def db_search():
        pg.keyboard.press('Control+k'); pg.wait_for_timeout(300)
        pg.keyboard.type('my database'); pg.wait_for_timeout(300); pg.keyboard.press('Enter'); pg.wait_for_timeout(600)
        dlg = pg.locator('dialog[open]')
        src = open(os.path.join(args.out, 'all_proteins.faa')).read().split('>')[1:11]
        db = os.path.join(args.out, 'my_db.faa'); open(db, 'w').write(''.join('>' + x for x in src))
        dlg.locator('input[type=file]').set_input_files(db); pg.wait_for_timeout(400)
        dlg.locator('button.primary', has_text='Search').click()
        expect(dlg.locator('b', has_text='genes have a hit')).to_be_visible(timeout=240000)
        n = int(dlg.locator('b', has_text='genes have a hit').inner_text().split()[0].replace(',', ''))
        assert 10 <= n <= 43, n
        assert '100.0%' in dlg.locator('tbody tr').first.inner_text()
        pg.screenshot(path=os.path.join(args.out, 'db_search.png'))
        with pg.expect_download() as d:
            dlg.locator('button', has_text='Save BLAST table').click()
        tsv = os.path.join(args.out, 'hits.tsv'); d.value.save_as(tsv)
        assert all(len(l.split('\t')) == 12 for l in open(tsv).read().strip().split('\n'))
        with pg.expect_download() as d:
            dlg.locator('button', has_text='Save as Excel').click()
        assert d.value.suggested_filename.endswith('.xlsx')
        dlg.locator('button', has_text='Select genes with a hit').click(); pg.wait_for_timeout(500)
    run(pg, 'search the genes in a FASTA database', db_search)

    def coords_undo():
        pg.keyboard.press('Control+k'); pg.wait_for_timeout(300)
        pg.keyboard.type('region by coordinates'); pg.wait_for_timeout(300); pg.keyboard.press('Enter'); pg.wait_for_timeout(500)
        dlg = pg.locator('dialog[open]')
        dlg.locator('input').fill('5000-5600'); pg.wait_for_timeout(200)
        assert '601 bp' in dlg.inner_text()
        dlg.locator('button.primary').click(); pg.wait_for_timeout(800)
        assert pg.locator('dialog[open]').count() == 0
        expect(pg.get_by_text('601 bp', exact=True).first).to_be_visible()
        assert pg.get_by_text('Design qPCR').count() >= 1
        pg.screenshot(path=os.path.join(args.out, 'coords.png'))
    run(pg, 'select a region by typed coordinates', coords_undo)

    def undo_redo():
        pg.get_by_role('button', name='Add feature here').click(); pg.wait_for_timeout(500)
        pg.locator('button.primary', has_text='Add').last.click(); pg.wait_for_timeout(1500)
        undo = pg.locator('footer.status button', has_text='Undo')
        expect(undo).to_be_visible()
        undo.click(); pg.wait_for_timeout(1500)
        expect(pg.locator('footer.status button', has_text='Redo')).to_be_visible()
        assert pg.locator('footer.status button', has_text='Undo').count() == 0
        pg.keyboard.press('Control+y'); pg.wait_for_timeout(1500)
        expect(pg.locator('footer.status button', has_text='Undo')).to_be_visible()
        pg.keyboard.press('Control+z'); pg.wait_for_timeout(1200)
    run(pg, 'undo and redo of an annotation change', undo_redo)

    def units_and_databases():
        tab(pg, 'Operons')
        pg.locator('.pp button[role=tab]', has_text='Transcription units').click(); pg.wait_for_timeout(1500)
        txt = pg.locator('.pp').inner_text()
        assert 'transcription units' in txt and "5′ UTR" in txt, txt[:200]
        with pg.expect_download() as d:
            pg.locator('.pp button', has_text='Save as Excel').click()
        assert d.value.suggested_filename.endswith('_transcription_and_signals.xlsx')
        pg.screenshot(path=os.path.join(args.out, 'units.png'))
        pg.keyboard.press('Control+k'); pg.wait_for_timeout(300)
        pg.keyboard.type('databases'); pg.wait_for_timeout(300); pg.keyboard.press('Enter'); pg.wait_for_timeout(500)
        dlg = pg.locator('dialog[open]')
        for name in ['UniProtKB/Swiss-Prot', 'MEROPS', 'TCDB', 'VFDB', 'CARD']:
            assert name in dlg.inner_text(), name
        assert dlg.locator('button', has_text='Licence:').count() == 5
        assert dlg.locator('button', has_text='Download').count() >= 1 or dlg.locator('button', has_text='Search my genes in it').count() >= 1
        pg.screenshot(path=os.path.join(args.out, 'databases.png'))
        dlg.locator('button[aria-label=Close]').click(); pg.wait_for_timeout(300)
    run(pg, 'transcription units tab and databases page', units_and_databases)

    def heatmap_units_motif():
        tab(pg, 'Genes')
        boxes = pg.locator('.row .ck input')
        for i in range(2, 8):
            boxes.nth(i).click(); pg.wait_for_timeout(80)
        tab(pg, 'Gene expression'); pg.wait_for_timeout(600)
        with pg.expect_download() as d:
            pg.locator('#gbx-analysis-pane select.exp').select_option('all')
        assert d.value.suggested_filename.endswith('_expression_all_units.xlsx')
        pg.locator('button', has_text='Plot selected').click(); pg.wait_for_timeout(600)
        dlg = pg.locator('dialog[open]')
        assert dlg.locator('svg rect').count() >= 6 * 3, dlg.locator('svg rect').count()
        pg.screenshot(path=os.path.join(args.out, 'heatmap.png'))
        dlg.locator('button.primary', has_text='Close').click(); pg.wait_for_timeout(300)
        tab(pg, 'Operons')
        pp = pg.locator('.pp')
        pp.locator('button[role=tab]', has_text='Motif search').click(); pg.wait_for_timeout(300)
        pp.locator('details.known summary').click()
        pp.locator('details.known textarea').fill('TTGACAATTAATCATCG\nTTGACATTTAATCGTCG\nTTGACAATTTATCATCC')
        pp.locator('button', has_text='Search with 3 sites').click(); pg.wait_for_timeout(2500)
        assert 'consensus of your 3 sites' in pp.inner_text(), pp.inner_text()[:300]
        pg.screenshot(path=os.path.join(args.out, 'motif_matrix.png'))
    run(pg, 'all units Excel, heatmap of selected genes, motif from known sites', heatmap_units_motif)

    pg.screenshot(path=os.path.join(args.out, 'final.png'))
    b.close()

fails = [r for r in results if r[1] == 'FAIL']
print(f'\n{len(results) - len(fails)}/{len(results)} steps passed; {len(errors)} page/console errors')
for e in errors[:20]:
    print('  ', e[:200])
sys.exit(1 if fails or errors else 0)
