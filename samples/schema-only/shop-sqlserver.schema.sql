USE [shop]
GO
/****** Object:  Table [dbo].[cust_mst] ******/
SET ANSI_NULLS ON
GO
SET QUOTED_IDENTIFIER ON
GO
CREATE TABLE [dbo].[cust_mst](
	[c_id] [int] NOT NULL,
	[c_nm] [varchar](60) NOT NULL,
	[c_city] [varchar](40) NOT NULL,
	[c_seg] [varchar](10) NOT NULL,
PRIMARY KEY CLUSTERED 
(
	[c_id] ASC
)WITH (PAD_INDEX = OFF, STATISTICS_NORECOMPUTE = OFF, IGNORE_DUP_KEY = OFF, ALLOW_ROW_LOCKS = ON, ALLOW_PAGE_LOCKS = ON, OPTIMIZE_FOR_SEQUENTIAL_KEY = OFF) ON [PRIMARY]
) ON [PRIMARY]
GO
/****** Object:  Table [dbo].[ord_hdr] ******/
SET ANSI_NULLS ON
GO
SET QUOTED_IDENTIFIER ON
GO
CREATE TABLE [dbo].[ord_hdr](
	[o_id] [int] NOT NULL,
	[c_id] [int] NOT NULL,
	[o_dt] [date] NOT NULL,
	[ship_dt] [date] NULL,
	[sts] [char](1) NOT NULL,
PRIMARY KEY CLUSTERED 
(
	[o_id] ASC
)WITH (PAD_INDEX = OFF, STATISTICS_NORECOMPUTE = OFF, IGNORE_DUP_KEY = OFF, ALLOW_ROW_LOCKS = ON, ALLOW_PAGE_LOCKS = ON, OPTIMIZE_FOR_SEQUENTIAL_KEY = OFF) ON [PRIMARY]
) ON [PRIMARY]
GO
/****** Object:  Table [dbo].[ord_ln] ******/
SET ANSI_NULLS ON
GO
SET QUOTED_IDENTIFIER ON
GO
CREATE TABLE [dbo].[ord_ln](
	[o_id] [int] NOT NULL,
	[p_id] [int] NOT NULL,
	[qty] [int] NOT NULL,
	[rate] [decimal](10, 2) NOT NULL,
	[disc_pct] [decimal](5, 2) NOT NULL,
PRIMARY KEY CLUSTERED 
(
	[o_id] ASC,
	[p_id] ASC
)WITH (PAD_INDEX = OFF, STATISTICS_NORECOMPUTE = OFF, IGNORE_DUP_KEY = OFF, ALLOW_ROW_LOCKS = ON, ALLOW_PAGE_LOCKS = ON, OPTIMIZE_FOR_SEQUENTIAL_KEY = OFF) ON [PRIMARY]
) ON [PRIMARY]
GO
/****** Object:  Table [dbo].[pay_txn] ******/
SET ANSI_NULLS ON
GO
SET QUOTED_IDENTIFIER ON
GO
CREATE TABLE [dbo].[pay_txn](
	[pay_id] [int] NOT NULL,
	[o_id] [int] NOT NULL,
	[pay_dt] [date] NOT NULL,
	[amt] [decimal](12, 2) NOT NULL,
	[pay_mode] [varchar](10) NOT NULL,
PRIMARY KEY CLUSTERED 
(
	[pay_id] ASC
)WITH (PAD_INDEX = OFF, STATISTICS_NORECOMPUTE = OFF, IGNORE_DUP_KEY = OFF, ALLOW_ROW_LOCKS = ON, ALLOW_PAGE_LOCKS = ON, OPTIMIZE_FOR_SEQUENTIAL_KEY = OFF) ON [PRIMARY]
) ON [PRIMARY]
GO
/****** Object:  Table [dbo].[prd_mst] ******/
SET ANSI_NULLS ON
GO
SET QUOTED_IDENTIFIER ON
GO
CREATE TABLE [dbo].[prd_mst](
	[p_id] [int] NOT NULL,
	[p_nm] [varchar](60) NOT NULL,
	[p_cat] [varchar](30) NOT NULL,
	[price] [decimal](10, 2) NOT NULL,
PRIMARY KEY CLUSTERED 
(
	[p_id] ASC
)WITH (PAD_INDEX = OFF, STATISTICS_NORECOMPUTE = OFF, IGNORE_DUP_KEY = OFF, ALLOW_ROW_LOCKS = ON, ALLOW_PAGE_LOCKS = ON, OPTIMIZE_FOR_SEQUENTIAL_KEY = OFF) ON [PRIMARY]
) ON [PRIMARY]
GO
/****** Object:  View [dbo].[v_order_total] ******/
SET ANSI_NULLS ON
GO
SET QUOTED_IDENTIFIER ON
GO
CREATE VIEW [dbo].[v_order_total] AS
SELECT o_id, SUM(ROUND(qty * rate * (1 - disc_pct / 100), 2)) AS total FROM ord_ln GROUP BY o_id;
GO
ALTER TABLE [dbo].[ord_hdr]  WITH CHECK ADD FOREIGN KEY([c_id])
REFERENCES [dbo].[cust_mst] ([c_id])
GO
ALTER TABLE [dbo].[ord_ln]  WITH CHECK ADD FOREIGN KEY([o_id])
REFERENCES [dbo].[ord_hdr] ([o_id])
GO
ALTER TABLE [dbo].[ord_ln]  WITH CHECK ADD FOREIGN KEY([p_id])
REFERENCES [dbo].[prd_mst] ([p_id])
GO
EXEC sys.sp_addextendedproperty @name=N'MS_Description', @value=N'Order header, one row per order' , @level0type=N'SCHEMA',@level0name=N'dbo', @level1type=N'TABLE',@level1name=N'ord_hdr'
GO
EXEC sys.sp_addextendedproperty @name=N'MS_Description', @value=N'N=New, S=Shipped, C=Cancelled, R=Returned' , @level0type=N'SCHEMA',@level0name=N'dbo', @level1type=N'TABLE',@level1name=N'ord_hdr', @level2type=N'COLUMN',@level2name=N'sts'
GO
