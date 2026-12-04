from pathlib import Path
import gzip, io, re, struct as s
root=Path('testdata/example')
expected=[('control_1',47176),('control_2',49148),('control_3',54441),('heat_1',41103),('heat_2',63949),('heat_3',36317)]
genbank=[(name.encode(),int(length)) for name,length in re.findall(r'^LOCUS\s+(\S+)\s+(\d+)',(root/'example_genome.gbk').read_text(),re.M)]
def get(stream, fmt):
    fmt='<'+fmt
    return s.unpack(fmt,stream.read(s.calcsize(fmt)))
for stem,count in expected:
    payload=(root/f'{stem}.bam').read_bytes()
    offset=0
    blocks={}
    raw=bytearray()
    while offset<len(payload):
        assert payload[offset:offset+4]==b'\x1f\x8b\x08\x04'
        size=s.unpack_from('<H',payload,offset+16)[0]+1
        data=gzip.decompress(payload[offset:offset+size])
        blocks[offset]=len(raw),len(data)
        raw.extend(data)
        offset+=size
    assert not data and offset==len(payload)
    f=io.BytesIO(raw)
    assert f.read(4)==b'BAM\1'
    h,=get(f,'i')
    assert b'SO:coordinate' in f.read(h)
    n,=get(f,'i')
    assert n==len(genbank)
    for name,length in genbank:
        nn,=get(f,'i')
        assert f.read(nn)==name+b'\0'
        assert get(f,'i')==(length,)
    observed=[]; previous=(-1,-1)
    while f.tell()<len(raw):
        entry=f.tell()
        size,=get(f,'i')
        ri,start,nname,mapq,bin_id,nops,flags,nbase,mate,mpos,tlen=get(f,'iiBBHHHiiii')
        assert (ri,start)>=previous and flags in (0,16) and nbase==100 and nops>=1
        previous=(ri,start)
        name=f.read(nname)
        assert name.startswith(stem.encode()+b'.') and name.endswith(b'\0')
        cigar=get(f,'I'*nops)
        assert sum(c>>4 for c in cigar if c&15 in (0,1))==100
        span=sum(c>>4 for c in cigar if c&15 in (0,2))
        end=start+span
        assert end<=genbank[ri][1]
        assert len(f.read(150))==150  # 4-bit sequence (50 bytes) + qualities (100)
        f.seek(entry+4+size)  # optional tags (NH, RG...) are not checked
        observed.append((entry,ri,start,end,bin_id))
    assert len(observed)==count
    ix=io.BytesIO((root/f'{stem}.bam.bai').read_bytes())
    assert ix.read(4)==b'BAI\1' and get(ix,'i')==(n,)
    def unvirtual(vo):
        start, length=blocks[vo>>16]
        assert (vo&65535)<=length
        return start+(vo&65535)
    for ri in range(n):
        bins={}
        nb,=get(ix,'i')
        for _ in range(nb):
            b,k=get(ix,'Ii')
            chunks=[get(ix,'QQ') for _ in range(k)]
            if b==37450: continue  # samtools pseudo-bin: mapped/unmapped counts, not offsets
            bins[b]=[tuple(map(unvirtual,c)) for c in chunks]
        nw,=get(ix,'i')
        linear=[unvirtual(v) for v in get(ix,'Q'*nw)]
        for entry, ref, start, end, b in observed:
            if ref!=ri: continue
            # htslib moves the chunks of small bins into their parent bin, so look up the ancestors too
            chain=[b]
            while chain[-1]>0: chain.append((chain[-1]-1)>>3)
            assert any(a<=entry<z for c in chain for a,z in bins.get(c,[]))
            assert all(linear[k]<=entry for k in range(start>>14,((end-1)>>14)+1))
    rest=ix.read()
    assert rest in (b'', b'\0'*8)  # optional count of reads without coordinates
    print(f'{stem}: {count:,} records, 4 references, BGZF CRC, sorted BAM, CIGAR, BAI offsets and coverage OK')
